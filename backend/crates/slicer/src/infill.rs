//! Rectilinear infill: parallel lines clipped to a region with the even-odd scanline rule.

use clipper2_rust::{Paths64, Point64};

use crate::geom::{SCALE, rotate};

/// One straight extrusion line.
pub type Line = [Point64; 2];

/// Parallel lines at `angle_deg`, `spacing_mm` apart, covering `region`. Lines are returned in
/// scan order with alternating direction (boustrophedon), so consecutive lines are close.
/// Lines shorter than `min_len_mm` are dropped.
#[must_use]
pub fn hatch(region: &Paths64, angle_deg: f64, spacing_mm: f64, min_len_mm: f64) -> Vec<Line> {
    if region.is_empty() || spacing_mm <= 0.0 {
        return Vec::new();
    }
    let a = angle_deg.to_radians();
    let (cos, sin) = (a.cos(), a.sin());
    // rotate the region by -angle, hatch horizontally, rotate the lines back
    let rotated: Vec<Vec<Point64>> = region
        .iter()
        .map(|p| p.iter().map(|&q| rotate(q, cos, -sin)).collect())
        .collect();
    let (min_y, max_y) = rotated
        .iter()
        .flatten()
        .fold((i64::MAX, i64::MIN), |(lo, hi), p| {
            (lo.min(p.y), hi.max(p.y))
        });
    let step = (spacing_mm * SCALE).round() as i64;
    let min_len = (min_len_mm * SCALE) as i64;
    // anchor the grid at multiples of the spacing so neighbouring layers line up
    let mut y = min_y.div_euclid(step) * step + step / 2;
    let mut lines = Vec::new();
    let mut xs: Vec<i64> = Vec::new();
    let mut flip = false;
    while y < max_y {
        xs.clear();
        for path in &rotated {
            for (i, p) in path.iter().enumerate() {
                let q = path[(i + 1) % path.len()];
                // half-open rule: an edge counts if y is in [min(y), max(y))
                if (p.y <= y) != (q.y <= y) {
                    let t = (y - p.y) as f64 / (q.y - p.y) as f64;
                    xs.push(p.x + ((q.x - p.x) as f64 * t).round() as i64);
                }
            }
        }
        xs.sort_unstable();
        let mut row: Vec<Line> = xs
            .chunks_exact(2)
            .filter(|c| c[1] - c[0] >= min_len)
            .map(|c| {
                [
                    rotate(Point64::new(c[0], y), cos, sin),
                    rotate(Point64::new(c[1], y), cos, sin),
                ]
            })
            .collect();
        if flip {
            row.reverse();
            for l in &mut row {
                l.swap(0, 1);
            }
        }
        lines.extend(row);
        flip = !flip;
        y += step;
    }
    lines
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geom::{dist, rect};

    #[test]
    fn horizontal_lines_in_a_square() {
        let lines = hatch(&vec![rect(0.0, 0.0, 10.0, 10.0)], 0.0, 1.0, 0.0);
        assert_eq!(lines.len(), 10);
        for l in &lines {
            assert!((dist(l[0], l[1]) - 10.0).abs() < 1e-6);
        }
        // boustrophedon: the second line starts where the first ended (x = 10)
        assert!((crate::geom::mm(lines[1][0].x) - 10.0).abs() < 1e-6);
    }

    #[test]
    fn a_hole_splits_lines() {
        let region =
            crate::geom::normalise(&vec![rect(0.0, 0.0, 10.0, 10.0), rect(4.0, 2.0, 6.0, 8.0)]);
        let lines = hatch(&region, 0.0, 1.0, 0.0);
        // rows 2.5 .. 7.5 are split by the hole (6 × 2), the other 4 rows are whole
        assert_eq!(lines.len(), 16);
    }

    #[test]
    fn diagonal_lines_cover_the_area() {
        let lines = hatch(&vec![rect(0.0, 0.0, 10.0, 10.0)], 45.0, 0.5, 0.0);
        let total: f64 = lines.iter().map(|l| dist(l[0], l[1])).sum();
        // area / spacing = 100 / 0.5 = 200 mm of line
        assert!((total - 200.0).abs() < 5.0, "{total}");
    }
}
