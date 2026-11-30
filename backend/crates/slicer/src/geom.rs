//! Integer geometry helpers around Clipper2 (coordinates in nanometres).

use clipper2_rust::{
    EndType, FillRule, JoinType, Path64, Paths64, Point64, area, difference_64, inflate_paths_64,
    intersect_64, union_subjects_64,
};

/// Integer units per millimetre.
pub const SCALE: f64 = 1_000_000.0;

#[must_use]
pub fn units(mm: f64) -> i64 {
    (mm * SCALE).round() as i64
}

#[must_use]
pub fn mm(units: i64) -> f64 {
    units as f64 / SCALE
}

#[must_use]
pub fn point(x_mm: f64, y_mm: f64) -> Point64 {
    Point64::new(units(x_mm), units(y_mm))
}

/// Grow (positive) or shrink (negative) closed polygons by `delta_mm`.
#[must_use]
pub fn offset(paths: &Paths64, delta_mm: f64) -> Paths64 {
    if paths.is_empty() {
        return Paths64::new();
    }
    inflate_paths_64(
        paths,
        delta_mm * SCALE,
        JoinType::Miter,
        EndType::Polygon,
        3.0,
        0.0,
    )
}

/// Normalise arbitrary (possibly self-overlapping or inconsistently oriented) loops into
/// clean polygons with holes, using the even-odd rule.
#[must_use]
pub fn normalise(loops: &Paths64) -> Paths64 {
    union_subjects_64(loops, FillRule::EvenOdd)
}

#[must_use]
pub fn union(a: &Paths64, b: &Paths64) -> Paths64 {
    let mut all = a.clone();
    all.extend(b.iter().cloned());
    union_subjects_64(&all, FillRule::NonZero)
}

#[must_use]
pub fn difference(a: &Paths64, b: &Paths64) -> Paths64 {
    if a.is_empty() || b.is_empty() {
        return a.clone();
    }
    difference_64(a, b, FillRule::NonZero)
}

#[must_use]
pub fn intersection(a: &Paths64, b: &Paths64) -> Paths64 {
    if a.is_empty() || b.is_empty() {
        return Paths64::new();
    }
    intersect_64(a, b, FillRule::NonZero)
}

/// Net area in mm² (holes count negative).
#[must_use]
pub fn area_mm2(paths: &Paths64) -> f64 {
    paths.iter().map(area).sum::<f64>() / (SCALE * SCALE)
}

/// Remove polygons (and holes) whose absolute area is below `min_mm2`.
#[must_use]
pub fn drop_small(paths: Paths64, min_mm2: f64) -> Paths64 {
    let min = min_mm2 * SCALE * SCALE;
    paths.into_iter().filter(|p| area(p).abs() >= min).collect()
}

/// Euclidean distance in mm.
#[must_use]
pub fn dist(a: Point64, b: Point64) -> f64 {
    let dx = (a.x - b.x) as f64;
    let dy = (a.y - b.y) as f64;
    (dx * dx + dy * dy).sqrt() / SCALE
}

#[must_use]
pub fn rotate(p: Point64, cos: f64, sin: f64) -> Point64 {
    let (x, y) = (p.x as f64, p.y as f64);
    Point64::new(
        (x * cos - y * sin).round() as i64,
        (x * sin + y * cos).round() as i64,
    )
}

/// Does the segment `a`–`b` cross the boundary of `zone`, or leave it?
/// (Both ends outside, or any proper intersection with an edge.)
#[must_use]
pub fn crosses(zone: &Paths64, a: Point64, b: Point64) -> bool {
    use clipper2_rust::{PointInPolygonResult, point_in_polygon};
    let inside = |p: Point64| {
        zone.iter()
            .filter(|path| point_in_polygon(p, path) != PointInPolygonResult::IsOutside)
            .count()
            % 2
            == 1
    };
    if !inside(a) || !inside(b) {
        return true;
    }
    let orient = |p: Point64, q: Point64, r: Point64| -> i128 {
        i128::from(q.x - p.x) * i128::from(r.y - p.y)
            - i128::from(q.y - p.y) * i128::from(r.x - p.x)
    };
    zone.iter().any(|path| {
        (0..path.len()).any(|i| {
            let (c, d) = (path[i], path[(i + 1) % path.len()]);
            let (o1, o2) = (orient(a, b, c), orient(a, b, d));
            let (o3, o4) = (orient(c, d, a), orient(c, d, b));
            (o1 > 0) != (o2 > 0) && o1 != 0 && o2 != 0 && (o3 > 0) != (o4 > 0) && o3 != 0 && o4 != 0
        })
    })
}

/// Rectangle helper for tests.
#[must_use]
pub fn rect(x0: f64, y0: f64, x1: f64, y1: f64) -> Path64 {
    vec![point(x0, y0), point(x1, y0), point(x1, y1), point(x0, y1)]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shrinking_a_square_by_one_mm_on_each_side() {
        let sq = vec![rect(0.0, 0.0, 10.0, 10.0)];
        let inner = offset(&sq, -1.0);
        assert!((area_mm2(&inner) - 64.0).abs() < 1e-6);
    }

    #[test]
    fn normalise_turns_nested_loops_into_a_polygon_with_a_hole() {
        // same orientation for both loops on purpose: even-odd still makes a hole
        let loops = vec![rect(0.0, 0.0, 10.0, 10.0), rect(2.0, 2.0, 8.0, 8.0)];
        assert!((area_mm2(&normalise(&loops)) - 64.0).abs() < 1e-6);
    }

    #[test]
    fn crossing_a_hole_or_leaving_the_zone_is_detected() {
        let zone = normalise(&vec![rect(0.0, 0.0, 10.0, 10.0), rect(4.0, 4.0, 6.0, 6.0)]);
        assert!(
            !crosses(&zone, point(1.0, 1.0), point(9.0, 1.0)),
            "along the bottom: inside"
        );
        assert!(
            crosses(&zone, point(1.0, 5.0), point(9.0, 5.0)),
            "through the hole"
        );
        assert!(
            crosses(&zone, point(1.0, 1.0), point(12.0, 1.0)),
            "leaves the zone"
        );
    }

    #[test]
    fn difference_and_intersection() {
        let a = vec![rect(0.0, 0.0, 10.0, 10.0)];
        let b = vec![rect(5.0, 0.0, 15.0, 10.0)];
        assert!((area_mm2(&difference(&a, &b)) - 50.0).abs() < 1e-6);
        assert!((area_mm2(&intersection(&a, &b)) - 50.0).abs() < 1e-6);
        assert!((area_mm2(&union(&a, &b)) - 150.0).abs() < 1e-6);
    }
}
