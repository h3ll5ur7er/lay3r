//! `lay3r-toolpath` — ToolpathEngine: understands G-code that lay3r (or any slicer) produced.
//!
//! * [`analyse`] walks the G-code once: layers, extrusion, travel, time estimate, bounds.
//! * [`validate`] checks an artifact against a printer [`Envelope`] before it may be delivered
//!   (ADR-010 guard rail, STRIDE H-07). The safety envelope in deviced stays the last gate.
#![forbid(unsafe_code)]

use std::collections::BTreeMap;

/// What the printer can physically do — from the printer profile.
#[derive(Debug, Clone, PartialEq)]
pub struct Envelope {
    /// Allowed XY range, including purge-line areas outside the bed (e.g. Prusa's y = -3).
    pub min_xy: [f64; 2],
    pub max_xy: [f64; 2],
    pub max_z: f64,
    pub max_nozzle_temp: f64,
    pub max_bed_temp: f64,
    /// Maximum filament per mm of XY movement (catches unit errors and absurd flow).
    pub max_e_per_mm: f64,
    pub filament_diameter: f64,
}

impl Envelope {
    /// A conservative envelope for a 0.4 mm nozzle and 1.75 mm filament.
    #[must_use]
    pub fn for_bed(min_xy: [f64; 2], max_xy: [f64; 2], max_z: f64) -> Self {
        // 0.5 mm/mm: vendor intro lines use up to 0.31 (Prusa); unit errors are orders of magnitude above
        Self {
            min_xy,
            max_xy,
            max_z,
            max_nozzle_temp: 300.0,
            max_bed_temp: 120.0,
            max_e_per_mm: 0.5,
            filament_diameter: 1.75,
        }
    }
}

/// Per-feature statistics.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct FeatureStats {
    pub extruded_mm: f64,
    pub filament_mm: f64,
    pub seconds: f64,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Analysis {
    /// Layers announced with `;LAYER_CHANGE` (or z changes when absent).
    pub layers: Vec<LayerInfo>,
    pub filament_mm: f64,
    pub filament_volume_mm3: f64,
    pub extruded_mm: f64,
    pub travel_mm: f64,
    pub retractions: u32,
    /// Estimated print time in seconds (moves only; heating and homing are not included).
    pub estimated_seconds: f64,
    /// Bounding box of extruding moves.
    pub extrusion_min: [f64; 3],
    pub extrusion_max: [f64; 3],
    pub features: BTreeMap<String, FeatureStats>,
    pub max_nozzle_temp: f64,
    pub max_bed_temp: f64,
    pub lines: usize,
}

/// Where a layer starts in the file (byte offset) — used for progress → layer mapping on serial
/// printers and for streaming layers to the preview on demand.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LayerInfo {
    pub z: f64,
    pub byte_offset: usize,
    pub line: usize,
    pub start_seconds: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Violation {
    pub line: usize,
    pub rule: &'static str,
    pub detail: String,
}

/// Kinematics used by the time estimate (Marlin-style planner).
const ACCEL_MM_S2: f64 = 1000.0;
/// Marlin junction deviation in mm (≈ classic jerk of 8–10 mm/s).
const JUNCTION_DEVIATION_MM: f64 = 0.013;

/// A move as seen by the planner.
#[derive(Debug, Clone, Copy)]
struct Move {
    len: f64,
    v_max: f64,
    unit: [f64; 3],
    /// E-only moves (retractions) and the first move start and end at rest.
    stop: bool,
}

#[derive(Debug, Clone, Copy)]
struct State {
    pos: [f64; 4],
    absolute_xyz: bool,
    absolute_e: bool,
    feed_mm_min: f64,
}

/// Parse and walk the G-code. Never fails: unknown commands are ignored.
#[must_use]
pub fn analyse(gcode: &str) -> Analysis {
    walk(gcode, None).0
}

/// Analyse and check against `envelope`. An empty result means the artifact may be delivered.
#[must_use]
pub fn validate(gcode: &str, envelope: &Envelope) -> (Analysis, Vec<Violation>) {
    walk(gcode, Some(envelope))
}

#[allow(clippy::too_many_lines)]
fn walk(gcode: &str, env: Option<&Envelope>) -> (Analysis, Vec<Violation>) {
    let mut a = Analysis {
        extrusion_min: [f64::INFINITY; 3],
        extrusion_max: [f64::NEG_INFINITY; 3],
        ..Analysis::default()
    };
    let mut v: Vec<Violation> = Vec::new();
    let mut st = State {
        pos: [0.0; 4],
        absolute_xyz: true,
        absolute_e: true,
        feed_mm_min: 1500.0,
    };
    let mut feature = String::from("Custom");
    let mut layer_pending = false;
    let filament_d = env.map_or(1.75, |e| e.filament_diameter);
    let filament_area = std::f64::consts::PI * (filament_d / 2.0).powi(2);
    let mut offset = 0usize;
    let mut moves: Vec<Move> = Vec::new();
    // (feature, move index) for every extruding move, and the move index at every layer start
    let mut move_feature: Vec<Option<String>> = Vec::new();
    let mut layer_first_move: Vec<usize> = Vec::new();
    for (no, raw) in gcode.lines().enumerate() {
        let line_no = no + 1;
        let line_offset = offset;
        offset += raw.len() + 1;
        a.lines += 1;
        let (code, comment) = match raw.split_once(';') {
            Some((c, m)) => (c.trim(), m.trim()),
            None => (raw.trim(), ""),
        };
        if let Some(t) = comment.strip_prefix("TYPE:") {
            feature = t.to_string();
        } else if comment == "LAYER_CHANGE" {
            layer_pending = true;
        } else if let Some(z) = comment
            .strip_prefix("Z:")
            .and_then(|z| z.parse::<f64>().ok())
            && layer_pending
        {
            a.layers.push(LayerInfo {
                z,
                byte_offset: line_offset,
                line: line_no,
                start_seconds: 0.0,
            });
            layer_first_move.push(moves.len());
            layer_pending = false;
        }
        if code.is_empty() {
            continue;
        }
        let mut words = code.split_whitespace();
        let Some(cmd) = words.next() else { continue };
        let args: Vec<(char, f64)> = words
            .filter_map(|w| {
                let mut ch = w.chars();
                let letter = ch.next()?.to_ascii_uppercase();
                ch.as_str().parse::<f64>().ok().map(|x| (letter, x))
            })
            .collect();
        let arg = |l: char| args.iter().find(|(k, _)| *k == l).map(|(_, x)| *x);
        match cmd.to_ascii_uppercase().as_str() {
            "G90" => st.absolute_xyz = true,
            "G91" => st.absolute_xyz = false,
            "M82" => st.absolute_e = true,
            "M83" => st.absolute_e = false,
            "G92" => {
                for (i, l) in ['X', 'Y', 'Z', 'E'].into_iter().enumerate() {
                    if let Some(x) = arg(l) {
                        st.pos[i] = x;
                    }
                }
            }
            "G28" => {
                st.pos[0] = 0.0;
                st.pos[1] = 0.0;
                st.pos[2] = 0.0;
            }
            "M104" | "M109" => {
                let t = arg('S').unwrap_or(0.0);
                a.max_nozzle_temp = a.max_nozzle_temp.max(t);
                if let Some(e) = env
                    && t > e.max_nozzle_temp
                {
                    v.push(Violation {
                        line: line_no,
                        rule: "nozzle-temperature",
                        detail: format!("{t} °C > {} °C", e.max_nozzle_temp),
                    });
                }
            }
            "M140" | "M190" => {
                let t = arg('S').unwrap_or(0.0);
                a.max_bed_temp = a.max_bed_temp.max(t);
                if let Some(e) = env
                    && t > e.max_bed_temp
                {
                    v.push(Violation {
                        line: line_no,
                        rule: "bed-temperature",
                        detail: format!("{t} °C > {} °C", e.max_bed_temp),
                    });
                }
            }
            "G0" | "G1" => {
                if let Some(f) = arg('F')
                    && f > 0.0
                {
                    st.feed_mm_min = f;
                }
                let mut to = st.pos;
                for (i, l) in ['X', 'Y', 'Z'].into_iter().enumerate() {
                    if let Some(x) = arg(l) {
                        to[i] = if st.absolute_xyz { x } else { st.pos[i] + x };
                    }
                }
                let de = match arg('E') {
                    Some(e) if st.absolute_e => e - st.pos[3],
                    Some(e) => e,
                    None => 0.0,
                };
                to[3] = st.pos[3] + de;
                let dxy = (to[0] - st.pos[0]).hypot(to[1] - st.pos[1]);
                let dist = dxy.hypot(to[2] - st.pos[2]);
                let feed = st.feed_mm_min / 60.0;
                if dist > 0.0 {
                    let d = [to[0] - st.pos[0], to[1] - st.pos[1], to[2] - st.pos[2]];
                    moves.push(Move {
                        len: dist,
                        v_max: feed,
                        unit: [d[0] / dist, d[1] / dist, d[2] / dist],
                        stop: false,
                    });
                } else if de != 0.0 {
                    moves.push(Move {
                        len: de.abs(),
                        v_max: feed,
                        unit: [0.0; 3],
                        stop: true,
                    });
                }
                move_feature.resize(moves.len(), None);
                if de > 0.0 && dxy > 0.0 {
                    a.extruded_mm += dxy;
                    a.filament_mm += de;
                    for i in 0..3 {
                        a.extrusion_min[i] = a.extrusion_min[i].min(st.pos[i].min(to[i]));
                        a.extrusion_max[i] = a.extrusion_max[i].max(st.pos[i].max(to[i]));
                    }
                    let fs = a.features.entry(feature.clone()).or_default();
                    fs.extruded_mm += dxy;
                    fs.filament_mm += de;
                    if let Some(slot) = move_feature.last_mut() {
                        *slot = Some(feature.clone());
                    }
                    if let Some(e) = env
                        && de / dxy > e.max_e_per_mm
                    {
                        v.push(Violation {
                            line: line_no,
                            rule: "extrusion-rate",
                            detail: format!("{:.3} mm filament per mm", de / dxy),
                        });
                    }
                } else if de < 0.0 && dxy == 0.0 {
                    a.retractions += 1;
                } else if de <= 0.0 {
                    a.travel_mm += dist;
                }
                if let Some(e) = env {
                    let moved_xy = arg('X').is_some() || arg('Y').is_some();
                    if moved_xy
                        && (to[0] < e.min_xy[0] - 1e-6
                            || to[0] > e.max_xy[0] + 1e-6
                            || to[1] < e.min_xy[1] - 1e-6
                            || to[1] > e.max_xy[1] + 1e-6)
                    {
                        v.push(Violation {
                            line: line_no,
                            rule: "outside-bed",
                            detail: format!("X{:.2} Y{:.2}", to[0], to[1]),
                        });
                    }
                    if to[2] > e.max_z + 1e-6 {
                        v.push(Violation {
                            line: line_no,
                            rule: "above-max-z",
                            detail: format!("Z{:.2}", to[2]),
                        });
                    }
                    if de > 0.0 && to[2] < -1e-6 {
                        v.push(Violation {
                            line: line_no,
                            rule: "below-bed",
                            detail: format!("Z{:.2}", to[2]),
                        });
                    }
                }
                st.pos = to;
            }
            _ => {}
        }
    }
    a.filament_volume_mm3 = a.filament_mm * filament_area;
    let times = plan_times(&moves, ACCEL_MM_S2, JUNCTION_DEVIATION_MM);
    let mut elapsed = Vec::with_capacity(times.len() + 1);
    elapsed.push(0.0);
    for (i, t) in times.iter().enumerate() {
        elapsed.push(elapsed[i] + t);
        if let Some(Some(f)) = move_feature.get(i)
            && let Some(fs) = a.features.get_mut(f)
        {
            fs.seconds += t;
        }
    }
    a.estimated_seconds = elapsed.last().copied().unwrap_or(0.0);
    for (layer, &m) in a.layers.iter_mut().zip(&layer_first_move) {
        layer.start_seconds = elapsed[m];
    }
    if a.extruded_mm == 0.0 {
        a.extrusion_min = [0.0; 3];
        a.extrusion_max = [0.0; 3];
    }
    if v.len() > 50 {
        let n = v.len();
        v.truncate(50);
        v.push(Violation {
            line: 0,
            rule: "many-violations",
            detail: format!("{n} violations in total"),
        });
    }
    (a, v)
}

/// Look-ahead planner (as in Marlin): junction speeds from the junction-deviation model, then a
/// backward and a forward pass so every move is a trapezoid reachable with `accel`.
/// Returns the time of every move in seconds.
fn plan_times(moves: &[Move], accel: f64, jd: f64) -> Vec<f64> {
    let n = moves.len();
    if n == 0 {
        return Vec::new();
    }
    // maximum speed at the start of each move
    let mut entry = vec![0.0f64; n + 1];
    for i in 1..n {
        let (p, q) = (moves[i - 1], moves[i]);
        if p.stop || q.stop {
            continue;
        }
        let cos = -(p.unit[0] * q.unit[0] + p.unit[1] * q.unit[1] + p.unit[2] * q.unit[2]);
        let limit = p.v_max.min(q.v_max);
        entry[i] = if cos < -0.999_999 {
            limit // straight on
        } else if cos > 0.999_999 {
            0.0 // full reversal
        } else {
            let s = (0.5 * (1.0 - cos)).sqrt();
            (accel * jd * s / (1.0 - s)).sqrt().min(limit)
        };
    }
    // backward pass: we must be able to brake to the next entry speed
    for i in (0..n).rev() {
        let reachable = (entry[i + 1].powi(2) + 2.0 * accel * moves[i].len).sqrt();
        entry[i] = entry[i].min(reachable);
    }
    // forward pass: we must be able to accelerate to the next entry speed
    for i in 0..n {
        let reachable = (entry[i].powi(2) + 2.0 * accel * moves[i].len).sqrt();
        entry[i + 1] = entry[i + 1].min(reachable);
    }
    (0..n)
        .map(|i| trapezoid(moves[i].len, entry[i], entry[i + 1], moves[i].v_max, accel))
        .collect()
}

/// Time for `d` mm starting at `v0`, ending at `v1`, cruising at most at `vmax`.
fn trapezoid(d: f64, v0: f64, v1: f64, vmax: f64, a: f64) -> f64 {
    if d <= 0.0 || vmax <= 0.0 {
        return 0.0;
    }
    let da = (vmax * vmax - v0 * v0).max(0.0) / (2.0 * a);
    let dd = (vmax * vmax - v1 * v1).max(0.0) / (2.0 * a);
    if da + dd <= d {
        (vmax - v0) / a + (vmax - v1) / a + (d - da - dd) / vmax
    } else {
        let peak = ((2.0 * a * d + v0 * v0 + v1 * v1) / 2.0).sqrt().min(vmax);
        (peak - v0).max(0.0) / a + (peak - v1).max(0.0) / a
    }
}

#[cfg(test)]
#[allow(clippy::float_cmp, clippy::format_collect)]
mod tests {
    use super::*;

    const SAMPLE: &str = "\
G90\nM83\nM104 S215\nM140 S60\n\
;LAYER_CHANGE\n;Z:0.2\nG1 Z0.2 F720\n\
;TYPE:Outer wall\nG0 X10 Y10 F9000\nG1 X20 Y10 E0.5 F1200\nG1 X20 Y20 E0.5\n\
G1 E-0.8 F2100\nG0 X30 Y30 F9000\nG1 E0.8 F2100\n\
;LAYER_CHANGE\n;Z:0.4\nG1 Z0.4 F720\n;TYPE:Sparse infill\nG1 X40 Y30 E0.4 F3000\n";

    #[test]
    fn analyses_layers_extrusion_and_features() {
        let a = analyse(SAMPLE);
        assert_eq!(a.layers.len(), 2);
        assert_eq!(a.layers[1].z, 0.4);
        assert!(a.layers[1].byte_offset > a.layers[0].byte_offset);
        assert!((a.extruded_mm - 30.0).abs() < 1e-9);
        assert!(
            (a.filament_mm - 1.4).abs() < 1e-9,
            "retract and unretract cancel out"
        );
        assert_eq!(a.retractions, 1);
        assert_eq!(a.features["Outer wall"].extruded_mm, 20.0);
        assert_eq!(a.features["Sparse infill"].extruded_mm, 10.0);
        assert_eq!(a.extrusion_max, [40.0, 30.0, 0.4]);
        assert!(a.estimated_seconds > 1.0);
    }

    #[test]
    fn absolute_extrusion_is_supported() {
        let a = analyse("M82\nG92 E0\nG1 X10 E1\nG1 X20 E2\n");
        assert!((a.filament_mm - 2.0).abs() < 1e-9);
    }

    #[test]
    fn valid_sample_passes() {
        let env = Envelope::for_bed([0.0, 0.0], [250.0, 210.0], 210.0);
        let (_, v) = validate(SAMPLE, &env);
        assert!(v.is_empty(), "{v:?}");
    }

    #[test]
    fn violations_are_reported_with_line_numbers() {
        let env = Envelope::for_bed([0.0, 0.0], [100.0, 100.0], 50.0);
        let bad = "G90\nM83\nM104 S320\nG1 X150 Y10 F3000\nG1 Z60\nG1 X10 Y10 E100\n";
        let (_, v) = validate(bad, &env);
        let rules: Vec<_> = v.iter().map(|x| (x.line, x.rule)).collect();
        assert!(rules.contains(&(3, "nozzle-temperature")));
        assert!(rules.contains(&(4, "outside-bed")));
        assert!(rules.contains(&(5, "above-max-z")));
        assert!(rules.contains(&(6, "extrusion-rate")));
    }

    #[test]
    fn trapezoid_with_and_without_cruise() {
        assert!((trapezoid(100.0, 0.0, 0.0, 50.0, 1000.0) - (2.0 + 0.05)).abs() < 1e-9);
        assert!(
            (trapezoid(1.0, 0.0, 0.0, 100.0, 1000.0) - 2.0 * (1.0f64 / 1000.0).sqrt()).abs() < 1e-9
        );
    }

    #[test]
    fn a_finely_segmented_straight_line_takes_as_long_as_one_move() {
        let one = analyse("G1 X100 F3000\n").estimated_seconds;
        let many: String = (1..=100).map(|i| format!("G1 X{i}\n")).collect();
        let many = analyse(&format!("G1 F3000\n{many}")).estimated_seconds;
        assert!((one - many).abs() < 0.01, "{one} vs {many}");
    }

    #[test]
    fn corners_cost_time_but_gentle_curves_do_not_stop() {
        // a square (4 sharp corners) vs a 360-gon of similar perimeter
        let square = analyse("G1 F3000\nG1 X25\nG1 Y25\nG1 X0\nG1 Y0\n").estimated_seconds;
        let circle: String = (1..=360)
            .map(|i| {
                let a = f64::from(i).to_radians();
                format!(
                    "G1 X{:.4} Y{:.4}\n",
                    15.915 * a.sin(),
                    15.915 * (1.0 - a.cos())
                )
            })
            .collect();
        let circle = analyse(&format!("G1 F3000\n{circle}")).estimated_seconds;
        assert!(circle < square, "{circle} < {square}");
        assert!(
            circle < 100.0 / 50.0 * 1.25,
            "the 360-gon must not stop at every vertex: {circle}"
        );
    }

    #[test]
    fn garbage_input_does_not_panic() {
        let a = analyse("G1 Xabc Y\n\u{0}\u{1}\nM104 S\n;;;;\nG1 F-5 X1\n");
        assert_eq!(a.lines, 5);
    }
}
