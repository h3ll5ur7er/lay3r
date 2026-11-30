//! Cutting a mesh into planar cross-sections.
//!
//! Each triangle is assigned to the layers whose plane it crosses (bucketing, so the work is
//! proportional to the number of intersections, not triangles × layers). Segment endpoints are
//! identified by the mesh edge they lie on, which makes chaining into loops exact for manifold
//! meshes. The loops are normalised with the even-odd rule, so orientation errors in the mesh
//! do not matter.

use std::collections::HashMap;

use clipper2_rust::{Path64, Paths64, Point64};
use lay3r_mesh::Mesh;
use rayon::prelude::*;

use crate::geom::{SCALE, normalise};

/// Result of cutting one plane.
#[derive(Debug, Clone, Default)]
pub struct Section {
    /// Clean polygons with holes (outer loops positive, holes negative).
    pub polygons: Paths64,
    /// Loops that could not be closed (non-manifold mesh); they are dropped.
    pub open_loops: usize,
}

type EdgeKey = (u32, u32);

/// Cut `mesh` at every height in `zs` (must be ascending).
#[must_use]
pub fn slice_mesh(mesh: &Mesh, zs: &[f64]) -> Vec<Section> {
    let mut buckets: Vec<Vec<u32>> = vec![Vec::new(); zs.len()];
    for (ti, t) in mesh.triangles.iter().enumerate() {
        let tz = t.map(|i| mesh.vertices[i as usize][2]);
        let lo = tz.iter().copied().fold(f64::INFINITY, f64::min);
        let hi = tz.iter().copied().fold(f64::NEG_INFINITY, f64::max);
        // planes with lo <= z < hi can cross this triangle (a vertex at z counts as "above")
        let first = zs.partition_point(|&z| z < lo);
        let last = zs.partition_point(|&z| z < hi);
        for bucket in &mut buckets[first..last] {
            bucket.push(ti as u32);
        }
    }
    buckets
        .par_iter()
        .zip(zs.par_iter())
        .map(|(tris, &z)| cut(mesh, tris, z))
        .collect()
}

fn cut(mesh: &Mesh, tris: &[u32], z: f64) -> Section {
    let mut points: HashMap<EdgeKey, Point64> = HashMap::new();
    let mut segments: Vec<[EdgeKey; 2]> = Vec::with_capacity(tris.len());
    for &ti in tris {
        let t = mesh.triangles[ti as usize];
        let above = t.map(|i| mesh.vertices[i as usize][2] >= z);
        if above[0] == above[1] && above[1] == above[2] {
            continue;
        }
        let mut ends = [(0u32, 0u32); 2];
        let mut n = 0;
        for (a, b) in [(0, 1), (1, 2), (2, 0)] {
            if above[a] != above[b] {
                let (ia, ib) = (t[a], t[b]);
                let key = (ia.min(ib), ia.max(ib));
                points.entry(key).or_insert_with(|| {
                    let (pa, pb) = (mesh.vertices[ia as usize], mesh.vertices[ib as usize]);
                    let f = (z - pa[2]) / (pb[2] - pa[2]);
                    Point64::new(
                        ((pa[0] + f * (pb[0] - pa[0])) * SCALE).round() as i64,
                        ((pa[1] + f * (pb[1] - pa[1])) * SCALE).round() as i64,
                    )
                });
                if n < 2 {
                    ends[n] = key;
                }
                n += 1;
            }
        }
        if n == 2 {
            segments.push(ends);
        }
    }
    let (loops, open_loops) = chain(&segments, &points);
    Section {
        polygons: normalise(&loops),
        open_loops,
    }
}

/// Gaps up to this size (mm) between the two ends of an open chain are closed.
const CLOSE_GAP_MM: f64 = 1.0;

/// Join segments that share an edge key into loops. Open chains (non-manifold meshes) are walked
/// in both directions; they are closed when their ends are close, and counted as open otherwise.
fn chain(segments: &[[EdgeKey; 2]], points: &HashMap<EdgeKey, Point64>) -> (Paths64, usize) {
    let mut by_key: HashMap<EdgeKey, Vec<usize>> = HashMap::with_capacity(segments.len() * 2);
    for (si, s) in segments.iter().enumerate() {
        for k in s {
            by_key.entry(*k).or_default().push(si);
        }
    }
    let mut used = vec![false; segments.len()];
    // walk from `key` along unused segments; returns the keys visited and whether we hit `stop`
    let walk = |mut key: EdgeKey, stop: EdgeKey, used: &mut Vec<bool>| -> (Vec<EdgeKey>, bool) {
        let mut keys = Vec::new();
        loop {
            let Some(next) = by_key[&key].iter().copied().find(|&s| !used[s]) else {
                return (keys, false);
            };
            used[next] = true;
            let s = segments[next];
            key = if s[0] == key { s[1] } else { s[0] };
            if key == stop {
                return (keys, true);
            }
            keys.push(key);
        }
    };
    let mut loops = Paths64::new();
    let mut open = 0;
    for start in 0..segments.len() {
        if used[start] {
            continue;
        }
        used[start] = true;
        let [a, b] = segments[start];
        let (forward, closed) = walk(b, a, &mut used);
        let mut keys = vec![a, b];
        keys.extend(forward);
        if !closed {
            let (mut backward, _) = walk(a, b, &mut used);
            backward.reverse();
            backward.extend(keys);
            keys = backward;
        }
        let path: Path64 = keys.iter().map(|k| points[k]).collect();
        let gap = match (path.first(), path.last()) {
            (Some(&p), Some(&q)) => {
                (((p.x - q.x) as f64).hypot((p.y - q.y) as f64)) / crate::geom::SCALE
            }
            _ => f64::INFINITY,
        };
        if path.len() >= 3 && (closed || gap <= CLOSE_GAP_MM) {
            loops.push(path);
        } else {
            open += 1;
        }
    }
    (loops, open)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geom::area_mm2;
    use lay3r_mesh::primitives::{cuboid, tube};

    #[test]
    fn cube_section_is_a_square() {
        let cube = cuboid([0.0; 3], [20.0, 20.0, 20.0]);
        let s = slice_mesh(&cube, &[0.1, 10.0, 19.9]);
        for sec in &s {
            assert_eq!(sec.polygons.len(), 1);
            assert_eq!(sec.open_loops, 0);
            assert!((area_mm2(&sec.polygons) - 400.0).abs() < 1e-6);
        }
    }

    #[test]
    fn planes_exactly_on_a_face_cut_nothing() {
        // vertices on the plane count as "above", so a plane touching a face is not a cut;
        // the pipeline always cuts in the middle of a layer, never on a face
        let cube = cuboid([0.0; 3], [20.0, 20.0, 20.0]);
        let s = slice_mesh(&cube, &[0.0, 20.0]);
        assert!(s.iter().all(|x| x.polygons.is_empty() && x.open_loops == 0));
    }

    #[test]
    fn tube_section_has_a_hole() {
        let t = tube(10.0, 5.0, 10.0, 64);
        let s = &slice_mesh(&t, &[5.0])[0];
        assert_eq!(s.polygons.len(), 2, "outer loop + hole");
        let poly_area = |r: f64| 0.5 * 64.0 * r * r * (std::f64::consts::TAU / 64.0).sin();
        assert!((area_mm2(&s.polygons) - (poly_area(10.0) - poly_area(5.0))).abs() < 1e-3);
    }

    #[test]
    fn missing_triangle_leaves_an_open_loop_but_no_panic() {
        let mut cube = cuboid([0.0; 3], [20.0, 20.0, 20.0]);
        cube.triangles.remove(5); // break a side wall: a large gap
        let s = &slice_mesh(&cube, &[10.0])[0];
        assert_eq!(s.open_loops, 1, "one open chain, walked in both directions");
    }

    #[test]
    fn small_gaps_are_closed() {
        // a 256-sided tube with one outer facet missing: gap ≈ 0.25 mm, closed automatically
        let mut t = tube(10.0, 5.0, 10.0, 256);
        t.triangles.remove(0);
        let s = &slice_mesh(&t, &[2.0])[0];
        assert_eq!(s.open_loops, 0);
        assert_eq!(s.polygons.len(), 2);
    }

    #[test]
    fn planes_outside_the_model_are_empty() {
        let cube = cuboid([0.0; 3], [20.0, 20.0, 20.0]);
        let s = slice_mesh(&cube, &[-1.0, 25.0]);
        assert!(s.iter().all(|x| x.polygons.is_empty()));
    }
}
