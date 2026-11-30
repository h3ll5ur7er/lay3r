//! From cross-sections to printable regions: perimeters, solid (top/bottom) and sparse areas.

use clipper2_rust::Paths64;
use rayon::prelude::*;

use crate::geom::{difference, drop_small, intersection, offset, union};
use crate::settings::Flow;

/// The printable regions of one layer.
#[derive(Debug, Clone, Default)]
pub struct LayerRegions {
    /// Perimeter loops, index 0 = outer wall.
    pub walls: Vec<Paths64>,
    /// Area left for infill inside the innermost wall (with overlap).
    pub interior: Paths64,
    /// Part of `interior` that must be solid (top or bottom skin).
    pub solid: Paths64,
    /// Rest of `interior`, filled sparsely.
    pub sparse: Paths64,
}

/// Walls and interior of one layer. The outer wall's centre line sits half a line width inside the
/// outline; further walls follow at the flow spacing.
#[must_use]
pub fn walls(outline: &Paths64, count: u32, flow: Flow, infill_overlap: f64) -> LayerRegions {
    let w = flow.width;
    let s = flow.spacing();
    let mut walls = Vec::new();
    let mut inset = w / 2.0;
    for _ in 0..count {
        let loops = offset(outline, -inset);
        if loops.is_empty() {
            break;
        }
        walls.push(loops);
        inset += s;
    }
    // the interior starts half a spacing inside the innermost wall's centre line, minus the overlap
    let interior_inset = inset - s / 2.0 - infill_overlap * w;
    let interior = if walls.len() == count as usize {
        drop_small(offset(outline, -interior_inset), (w * w) / 4.0)
    } else {
        Paths64::new()
    };
    LayerRegions {
        walls,
        interior,
        ..LayerRegions::default()
    }
}

/// Split every layer's interior into solid and sparse parts.
///
/// A point of layer *i* is solid if it is not covered by all of the `top` layers above it, or not
/// supported by all of the `bottom` layers below it (layers beyond the model count as empty).
pub fn classify_skins(
    outlines: &[Paths64],
    layers: &mut [LayerRegions],
    top: u32,
    bottom: u32,
    min_area_mm2: f64,
) {
    let n = outlines.len();
    let covered = |range: std::ops::Range<usize>| -> Paths64 {
        let mut it = range.map(|j| &outlines[j]);
        let Some(first) = it.next() else {
            return Paths64::new();
        };
        it.fold(first.clone(), |acc, o| intersection(&acc, o))
    };
    let skins: Vec<(Paths64, Paths64)> = (0..n)
        .into_par_iter()
        .map(|i| {
            let interior = &layers[i].interior;
            if interior.is_empty() {
                return (Paths64::new(), Paths64::new());
            }
            let top = top as usize;
            let bottom = bottom as usize;
            let above = if i + top < n {
                covered(i + 1..i + 1 + top)
            } else {
                Paths64::new()
            };
            let below = if i >= bottom {
                covered(i - bottom..i)
            } else {
                Paths64::new()
            };
            let uncovered_top = if top == 0 {
                Paths64::new()
            } else {
                difference(interior, &above)
            };
            let uncovered_bottom = if bottom == 0 {
                Paths64::new()
            } else {
                difference(interior, &below)
            };
            let solid = drop_small(
                intersection(&union(&uncovered_top, &uncovered_bottom), interior),
                min_area_mm2,
            );
            let sparse = drop_small(difference(interior, &solid), min_area_mm2);
            (solid, sparse)
        })
        .collect();
    for (layer, (solid, sparse)) in layers.iter_mut().zip(skins) {
        layer.solid = solid;
        layer.sparse = sparse;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geom::{area_mm2, rect};

    const FLOW: Flow = Flow {
        width: 0.45,
        height: 0.2,
    };

    #[test]
    fn two_walls_in_a_square() {
        let outline = vec![rect(0.0, 0.0, 20.0, 20.0)];
        let r = walls(&outline, 2, FLOW, 0.0);
        assert_eq!(r.walls.len(), 2);
        let side0 = 20.0 - FLOW.width;
        assert!((area_mm2(&r.walls[0]) - side0 * side0).abs() < 1e-3);
        let side1 = side0 - 2.0 * FLOW.spacing();
        assert!(
            (area_mm2(&r.walls[1]) - side1 * side1).abs() < 1e-3,
            "nm rounding only"
        );
        // interior begins half a spacing inside the inner wall's centre line
        let si = side1 - FLOW.spacing();
        assert!((area_mm2(&r.interior) - si * si).abs() < 1e-3);
    }

    #[test]
    fn too_thin_for_walls_gives_no_interior() {
        let outline = vec![rect(0.0, 0.0, 1.0, 20.0)];
        let r = walls(&outline, 3, FLOW, 0.15);
        assert!(r.walls.len() < 3);
        assert!(r.interior.is_empty());
    }

    #[test]
    fn a_box_has_solid_bottom_and_top_and_sparse_middle() {
        let n = 20;
        let outlines: Vec<Paths64> = (0..n).map(|_| vec![rect(0.0, 0.0, 20.0, 20.0)]).collect();
        let mut layers: Vec<LayerRegions> =
            outlines.iter().map(|o| walls(o, 2, FLOW, 0.15)).collect();
        classify_skins(&outlines, &mut layers, 3, 2, 0.1);
        for (i, l) in layers.iter().enumerate() {
            let solid = !l.solid.is_empty();
            assert_eq!(solid, i < 2 || i >= n - 3, "layer {i}");
            assert_eq!(l.sparse.is_empty(), solid, "layer {i}");
        }
    }

    #[test]
    fn overhang_area_becomes_solid_bottom() {
        // a 10 mm wide pillar, then a 20 mm wide table top from layer 5
        let narrow = vec![rect(5.0, 0.0, 15.0, 20.0)];
        let wide = vec![rect(0.0, 0.0, 20.0, 20.0)];
        let outlines: Vec<Paths64> = (0..12)
            .map(|i| if i < 5 { narrow.clone() } else { wide.clone() })
            .collect();
        let mut layers: Vec<LayerRegions> =
            outlines.iter().map(|o| walls(o, 1, FLOW, 0.0)).collect();
        classify_skins(&outlines, &mut layers, 0, 2, 0.1);
        // layer 5 and 6: the overhanging wings are solid, the part above the pillar is sparse
        assert!(area_mm2(&layers[5].solid) > 150.0);
        assert!(area_mm2(&layers[5].sparse) > 50.0);
        assert!(layers[8].solid.is_empty());
    }
}
