//! `lay3r-slicer` — lay3r's native FDM slicing core (ADR-010).
//!
//! Pipeline: place the mesh on the bed → layer heights → cross-sections (parallel) → walls and
//! interior (parallel) → top/bottom skin classification (parallel) → infill lines → ordering →
//! Marlin G-code. Stage 1 of ADR-010; supports, seams strategies, bridges and variable-width walls
//! come later behind feature capabilities.
#![forbid(unsafe_code)]

pub mod gcode;
pub mod geom;
pub mod infill;
pub mod regions;
pub mod section;
pub mod settings;

use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use clipper2_rust::{Path64, Paths64, Point64};
use lay3r_mesh::Mesh;
use rayon::prelude::*;

use crate::gcode::{Role, Totals, Writer};
use crate::geom::{dist, drop_small, normalise, offset};
use crate::infill::hatch;
use crate::regions::{LayerRegions, classify_skins, walls};
pub use crate::settings::{Flow, PrintSettings, PrinterProfile, Speeds};

/// Features this core can do today. The UI only offers what is listed (ADR-010).
pub const FEATURES: &[&str] = &[
    "walls",
    "top-bottom-skin",
    "rectilinear-infill",
    "skirt",
    "retraction",
    "cooling",
];

#[derive(Debug, thiserror::Error, PartialEq)]
pub enum SliceError {
    #[error("these settings cannot print: {0}")]
    InvalidSettings(String),
    #[error("the model ({x:.1} × {y:.1} × {z:.1} mm) does not fit this printer")]
    DoesNotFit { x: f64, y: f64, z: f64 },
    #[error("the model is empty")]
    EmptyModel,
    #[error("slicing was cancelled")]
    Cancelled,
}

/// One layer of the print: its top height and thickness, in mm.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LayerZ {
    pub z: f64,
    pub height: f64,
}

/// Layer plan for a model of `model_height`: a first layer, then constant layers; the last layer
/// is thinned so the print ends exactly at the model's height.
#[must_use]
pub fn layer_plan(model_height: f64, first: f64, height: f64) -> Vec<LayerZ> {
    let mut out = Vec::new();
    if model_height <= 0.0 {
        return out;
    }
    let mut z = first.min(model_height);
    out.push(LayerZ { z, height: z });
    while z + 1e-9 < model_height {
        let h = height.min(model_height - z);
        if h < height * 0.25 {
            // a sliver: merge it into the previous layer instead of printing a 0.02 mm layer
            if let Some(last) = out.last_mut() {
                last.z += h;
                last.height += h;
            }
            break;
        }
        z += h;
        out.push(LayerZ { z, height: h });
    }
    out
}

#[derive(Debug, Clone, Default)]
pub struct StageTimings {
    pub section: Duration,
    pub regions: Duration,
    pub skins: Duration,
    pub toolpaths: Duration,
    pub total: Duration,
}

#[derive(Debug, Clone)]
pub struct SliceReport {
    pub layers: usize,
    pub model_volume_mm3: f64,
    pub totals: Totals,
    pub open_loops: usize,
    pub warnings: Vec<String>,
    pub timings: StageTimings,
}

#[derive(Debug, Clone)]
pub struct SliceOutput {
    pub gcode: String,
    pub report: SliceReport,
}

/// Slice `mesh` for `printer` with `settings`. The model is centred on the bed.
/// `cancel` is polled between stages (cooperative cancellation).
pub fn slice(
    mesh: &Mesh,
    printer: &PrinterProfile,
    settings: &PrintSettings,
    cancel: &AtomicBool,
) -> Result<SliceOutput, SliceError> {
    let t0 = Instant::now();
    settings
        .validate(printer)
        .map_err(SliceError::InvalidSettings)?;
    let mut mesh = mesh.clone();
    mesh.place_on_bed(printer.bed[0] / 2.0, printer.bed[1] / 2.0);
    let bb = mesh.bounding_box().ok_or(SliceError::EmptyModel)?;
    let [sx, sy, sz] = bb.size();
    if sx > printer.bed[0] || sy > printer.bed[1] || sz > printer.max_z {
        return Err(SliceError::DoesNotFit {
            x: sx,
            y: sy,
            z: sz,
        });
    }
    let check = || {
        if cancel.load(Ordering::Relaxed) {
            Err(SliceError::Cancelled)
        } else {
            Ok(())
        }
    };
    let mut warnings = Vec::new();
    let mut timings = StageTimings::default();

    // 1. cross-sections in the middle of each layer
    let t = Instant::now();
    let plan = layer_plan(sz, settings.first_layer_height, settings.layer_height);
    let planes: Vec<f64> = plan.iter().map(|l| l.z - l.height / 2.0).collect();
    let sections = section::slice_mesh(&mesh, &planes);
    let open_loops: usize = sections.iter().map(|s| s.open_loops).sum();
    if open_loops > 0 {
        warnings.push(format!(
            "{open_loops} cross-section loops were not closed (the mesh has holes)"
        ));
    }
    let outlines: Vec<Paths64> = sections
        .into_iter()
        .map(|s| drop_small(s.polygons, 0.01))
        .collect();
    timings.section = t.elapsed();
    check()?;

    // 2. walls and interior
    let t = Instant::now();
    let mut layers: Vec<LayerRegions> = outlines
        .par_iter()
        .zip(plan.par_iter())
        .map(|(o, l)| {
            walls(
                o,
                settings.perimeters,
                flow(settings, l.height),
                settings.infill_overlap,
            )
        })
        .collect();
    timings.regions = t.elapsed();
    check()?;

    // 3. top and bottom skins
    let t = Instant::now();
    let min_skin = settings.line_width * settings.line_width;
    classify_skins(
        &outlines,
        &mut layers,
        settings.top_layers,
        settings.bottom_layers,
        min_skin,
    );
    timings.skins = t.elapsed();
    check()?;

    // 4. toolpaths: infill lines per layer (parallel), then ordering and G-code (sequential)
    let t = Instant::now();
    let infill: Vec<(Vec<infill::Line>, Vec<infill::Line>)> = layers
        .par_iter()
        .zip(plan.par_iter())
        .enumerate()
        .map(|(i, (l, z))| infill_lines(l, settings, flow(settings, z.height), i))
        .collect();
    check()?;
    let mut w = Writer::new(printer, settings);
    w.start(plan.len());
    for (i, ((layer, z), (solid, sparse))) in layers.iter().zip(&plan).zip(&infill).enumerate() {
        let skirt = if i == 0 {
            skirt_loops(&outlines[0], settings, flow(settings, z.height))
        } else {
            Vec::new()
        };
        write_layer(&mut w, settings, i, *z, layer, &skirt, solid, sparse);
    }
    w.end(plan.last().map_or(0.0, |l| l.z));
    let (gcode, totals) = w.finish();
    timings.toolpaths = t.elapsed();
    timings.total = t0.elapsed();

    Ok(SliceOutput {
        gcode,
        report: SliceReport {
            layers: plan.len(),
            model_volume_mm3: mesh.volume().abs(),
            totals,
            open_loops,
            warnings,
            timings,
        },
    })
}

/// Order and emit everything of one layer: skirt, walls (inner first, outer last), solid, sparse.
#[allow(clippy::too_many_arguments)]
fn write_layer(
    w: &mut Writer<'_>,
    settings: &PrintSettings,
    index: usize,
    z: LayerZ,
    layer: &LayerRegions,
    skirt: &[Path64],
    solid: &[infill::Line],
    sparse: &[infill::Line],
) {
    w.layer(index, z.z, z.height);
    let f = flow(settings, z.height);
    let speed = |s: f64| {
        if index == 0 {
            settings.speeds.first_layer
        } else {
            s
        }
    };
    for lp in skirt {
        let start = nearest_index(lp, w.position());
        w.extrude(
            Role::Skirt,
            &closed_from(lp, start),
            f,
            speed(settings.speeds.skirt),
        );
    }
    for depth in (0..layer.walls.len()).rev() {
        let (role, s) = if depth == 0 {
            (Role::OuterWall, settings.speeds.outer_wall)
        } else {
            (Role::InnerWall, settings.speeds.inner_wall)
        };
        for lp in order_loops(&layer.walls[depth], w.position()) {
            let start = if depth == 0 {
                rear_index(lp)
            } else {
                nearest_index(lp, w.position())
            };
            w.extrude(role, &closed_from(lp, start), f, speed(s));
        }
    }
    // travels between infill lines that stay inside the innermost wall need no retraction
    let safe = layer
        .walls
        .last()
        .map(|inner| offset(inner, -f.width / 4.0));
    for line in solid {
        w.extrude_within(
            Role::SolidInfill,
            line,
            f,
            speed(settings.speeds.solid_infill),
            safe.as_ref(),
        );
    }
    for line in sparse {
        w.extrude_within(
            Role::SparseInfill,
            line,
            f,
            speed(settings.speeds.sparse_infill),
            safe.as_ref(),
        );
    }
}

fn flow(settings: &PrintSettings, height: f64) -> Flow {
    Flow {
        width: settings.line_width,
        height,
    }
}

fn infill_lines(
    layer: &LayerRegions,
    settings: &PrintSettings,
    f: Flow,
    index: usize,
) -> (Vec<infill::Line>, Vec<infill::Line>) {
    let alternate = if index.is_multiple_of(2) { 0.0 } else { 90.0 };
    let angle = settings.infill_angle_deg + alternate;
    let min_len = f.width / 2.0;
    let solid = hatch(&layer.solid, angle, f.spacing(), min_len);
    let sparse = if settings.infill_density >= 0.999 {
        hatch(&layer.sparse, angle, f.spacing(), min_len)
    } else if settings.infill_density > 0.0 {
        hatch(
            &layer.sparse,
            angle,
            f.spacing() / settings.infill_density,
            min_len,
        )
    } else {
        Vec::new()
    };
    (solid, sparse)
}

fn skirt_loops(first_layer: &Paths64, settings: &PrintSettings, f: Flow) -> Vec<Path64> {
    let base = normalise(first_layer);
    (0..settings.skirt_loops)
        .flat_map(|k| {
            let d = settings.skirt_distance + f.width / 2.0 + f64::from(k) * f.spacing();
            // only the outer contour of the grown shape; holes of the skirt are meaningless
            offset(&base, d)
                .into_iter()
                .filter(|p| clipper2_rust::area(p) > 0.0)
                .collect::<Vec<_>>()
        })
        .collect()
}

/// Loops in nearest-neighbour order starting from `from`.
fn order_loops(loops: &Paths64, from: Option<Point64>) -> Vec<&Path64> {
    let mut rest: Vec<&Path64> = loops.iter().filter(|p| p.len() >= 3).collect();
    let mut out = Vec::with_capacity(rest.len());
    let mut at = from;
    while !rest.is_empty() {
        let i = match at {
            Some(p) => rest
                .iter()
                .enumerate()
                .min_by(|a, b| {
                    dist(a.1[nearest_index(a.1, Some(p))], p)
                        .total_cmp(&dist(b.1[nearest_index(b.1, Some(p))], p))
                })
                .map_or(0, |(i, _)| i),
            None => 0,
        };
        let lp = rest.swap_remove(i);
        at = lp.first().copied();
        out.push(lp);
    }
    out
}

fn nearest_index(path: &Path64, from: Option<Point64>) -> usize {
    let Some(p) = from else { return 0 };
    path.iter()
        .enumerate()
        .min_by(|a, b| dist(*a.1, p).total_cmp(&dist(*b.1, p)))
        .map_or(0, |(i, _)| i)
}

/// Seam at the rear (largest y, then largest x): keeps the seam out of sight and aligned.
fn rear_index(path: &Path64) -> usize {
    path.iter()
        .enumerate()
        .max_by_key(|(_, p)| (p.y, p.x))
        .map_or(0, |(i, _)| i)
}

fn closed_from(path: &Path64, start: usize) -> Vec<Point64> {
    let mut out: Vec<Point64> = path[start..]
        .iter()
        .chain(&path[..start])
        .copied()
        .collect();
    if let Some(&first) = out.first() {
        out.push(first);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use lay3r_mesh::primitives::{cuboid, tube};

    fn no_cancel() -> AtomicBool {
        AtomicBool::new(false)
    }

    #[test]
    fn layer_plan_for_a_20mm_part() {
        let p = layer_plan(20.0, 0.2, 0.2);
        assert_eq!(p.len(), 100);
        assert!((p.last().unwrap().z - 20.0).abs() < 1e-9);
    }

    #[test]
    fn layer_plan_merges_a_sliver_into_the_last_layer() {
        let p = layer_plan(1.01, 0.2, 0.2);
        assert_eq!(p.len(), 5);
        assert!((p.last().unwrap().z - 1.01).abs() < 1e-9);
        assert!((p.last().unwrap().height - 0.21).abs() < 1e-9);
    }

    #[test]
    fn solid_cube_extrudes_its_own_volume() {
        // With 100 % infill the extruded plastic must equal the model volume (Slic3r flow model).
        let cube = cuboid([0.0; 3], [20.0, 20.0, 20.0]);
        let s = PrintSettings {
            infill_density: 1.0,
            skirt_loops: 0,
            ..PrintSettings::standard_pla()
        };
        let out = slice(&cube, &PrinterProfile::prusa_mk3s(), &s, &no_cancel()).unwrap();
        let ratio = out.report.totals.extrusion_volume_mm3 / 8000.0;
        assert!(
            (0.95..=1.03).contains(&ratio),
            "extruded {:.0} mm³ for 8000 mm³ ({ratio:.3})",
            out.report.totals.extrusion_volume_mm3
        );
    }

    #[test]
    fn sparse_cube_uses_much_less_plastic() {
        let cube = cuboid([0.0; 3], [20.0, 20.0, 20.0]);
        let out = slice(
            &cube,
            &PrinterProfile::prusa_mk3s(),
            &PrintSettings::standard_pla(),
            &no_cancel(),
        )
        .unwrap();
        let ratio = out.report.totals.extrusion_volume_mm3 / 8000.0;
        assert!((0.25..=0.55).contains(&ratio), "{ratio:.3}");
    }

    #[test]
    fn gcode_has_one_layer_change_per_layer_and_stays_on_the_bed() {
        let t = tube(15.0, 8.0, 10.0, 96);
        let printer = PrinterProfile::ender5_pro();
        let out = slice(&t, &printer, &PrintSettings::standard_pla(), &no_cancel()).unwrap();
        assert_eq!(
            out.gcode.matches(";LAYER_CHANGE").count(),
            out.report.layers
        );
        assert_eq!(out.report.layers, 50);
        for line in out
            .gcode
            .lines()
            .filter(|l| l.starts_with("G1 X") || l.starts_with("G0 X"))
        {
            let x: f64 = line
                .split_whitespace()
                .find_map(|w| w.strip_prefix('X'))
                .unwrap()
                .parse()
                .unwrap();
            assert!((0.0..=printer.bed[0]).contains(&x), "{line}");
        }
    }

    #[test]
    fn infill_travel_inside_the_walls_is_not_retracted() {
        let cube = cuboid([0.0; 3], [20.0, 20.0, 20.0]);
        let out = slice(
            &cube,
            &PrinterProfile::prusa_mk3s(),
            &PrintSettings::standard_pla(),
            &no_cancel(),
        )
        .unwrap();
        // roughly: one retraction per layer change and per wall/infill transition, not per line
        assert!(
            out.report.totals.retractions < out.report.layers as u32 * 4,
            "{}",
            out.report.totals.retractions
        );
    }

    #[test]
    fn too_big_model_does_not_fit() {
        let cube = cuboid([0.0; 3], [300.0, 20.0, 20.0]);
        let err = slice(
            &cube,
            &PrinterProfile::prusa_mk3s(),
            &PrintSettings::standard_pla(),
            &no_cancel(),
        )
        .unwrap_err();
        assert!(matches!(err, SliceError::DoesNotFit { .. }));
    }

    #[test]
    fn cancellation_is_honoured() {
        let cube = cuboid([0.0; 3], [20.0, 20.0, 20.0]);
        let cancel = AtomicBool::new(true);
        let err = slice(
            &cube,
            &PrinterProfile::prusa_mk3s(),
            &PrintSettings::standard_pla(),
            &cancel,
        )
        .unwrap_err();
        assert_eq!(err, SliceError::Cancelled);
    }
}
