//! `lay3r-mesh` — the one place where untrusted model files become triangle meshes.
//!
//! Shared by MeshEngine and the slicer, so both see exactly the same geometry
//! (residue of the hidden coupling ME–SE, see docs/Architecture/Residuality-analysis.md).
//! Every parser checks [`Limits`] *before* allocating, and never panics on input.

use std::collections::HashMap;

/// An indexed triangle mesh in millimetres. Triangles are counter-clockwise seen from outside.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Mesh {
    pub vertices: Vec<[f64; 3]>,
    pub triangles: Vec<[u32; 3]>,
}

/// Axis-aligned bounding box.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BoundingBox {
    pub min: [f64; 3],
    pub max: [f64; 3],
}

impl BoundingBox {
    #[must_use]
    pub fn size(&self) -> [f64; 3] {
        [
            self.max[0] - self.min[0],
            self.max[1] - self.min[1],
            self.max[2] - self.min[2],
        ]
    }
}

/// Hard limits checked before parsing (STRIDE H-07 D).
#[derive(Debug, Clone, Copy)]
pub struct Limits {
    pub max_bytes: usize,
    pub max_triangles: usize,
}

impl Default for Limits {
    fn default() -> Self {
        Self {
            max_bytes: 512 * 1024 * 1024,
            max_triangles: 10_000_000,
        }
    }
}

#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum MeshError {
    #[error("the file is {size} bytes, more than the limit of {limit}")]
    TooLarge { size: usize, limit: usize },
    #[error("the model has {count} triangles, more than the limit of {limit}")]
    TooManyTriangles { count: usize, limit: usize },
    #[error("this STL file is damaged: {0}")]
    Malformed(String),
    #[error("the model contains no triangles")]
    Empty,
}

impl Mesh {
    #[must_use]
    pub fn bounding_box(&self) -> Option<BoundingBox> {
        let first = *self.vertices.first()?;
        let mut bb = BoundingBox {
            min: first,
            max: first,
        };
        for v in &self.vertices {
            for a in 0..3 {
                bb.min[a] = bb.min[a].min(v[a]);
                bb.max[a] = bb.max[a].max(v[a]);
            }
        }
        Some(bb)
    }

    /// Enclosed volume in mm³ (divergence theorem). Positive for outward-facing triangles.
    #[must_use]
    pub fn volume(&self) -> f64 {
        self.triangles
            .iter()
            .map(|t| {
                let [a, b, c] = t.map(|i| self.vertices[i as usize]);
                (a[0] * (b[1] * c[2] - b[2] * c[1]) - a[1] * (b[0] * c[2] - b[2] * c[0])
                    + a[2] * (b[0] * c[1] - b[1] * c[0]))
                    / 6.0
            })
            .sum()
    }

    pub fn translate(&mut self, d: [f64; 3]) {
        for v in &mut self.vertices {
            v[0] += d[0];
            v[1] += d[1];
            v[2] += d[2];
        }
    }

    /// Centre the model on `(cx, cy)` and put its lowest point on z = 0.
    pub fn place_on_bed(&mut self, cx: f64, cy: f64) {
        if let Some(bb) = self.bounding_box() {
            self.translate([
                cx - bb.min[0].midpoint(bb.max[0]),
                cy - bb.min[1].midpoint(bb.max[1]),
                -bb.min[2],
            ]);
        }
    }

    /// Number of edges used by exactly two triangles vs. all edges — 1.0 means closed (manifold) mesh.
    #[must_use]
    pub fn closedness(&self) -> f64 {
        let mut edges: HashMap<(u32, u32), u32> = HashMap::new();
        for t in &self.triangles {
            for (a, b) in [(t[0], t[1]), (t[1], t[2]), (t[2], t[0])] {
                *edges.entry((a.min(b), a.max(b))).or_default() += 1;
            }
        }
        if edges.is_empty() {
            return 0.0;
        }
        edges.values().filter(|&&n| n == 2).count() as f64 / edges.len() as f64
    }

    /// Binary STL encoding (used by tests and fixture generators).
    #[must_use]
    pub fn to_binary_stl(&self) -> Vec<u8> {
        let mut out = vec![0u8; 80];
        out.extend_from_slice(&(self.triangles.len() as u32).to_le_bytes());
        for t in &self.triangles {
            let [a, b, c] = t.map(|i| self.vertices[i as usize]);
            let n = normal(a, b, c);
            for v in [n, a, b, c] {
                for x in v {
                    out.extend_from_slice(&(x as f32).to_le_bytes());
                }
            }
            out.extend_from_slice(&[0, 0]);
        }
        out
    }
}

fn normal(a: [f64; 3], b: [f64; 3], c: [f64; 3]) -> [f64; 3] {
    let u = [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
    let v = [c[0] - a[0], c[1] - a[1], c[2] - a[2]];
    let n = [
        u[1] * v[2] - u[2] * v[1],
        u[2] * v[0] - u[0] * v[2],
        u[0] * v[1] - u[1] * v[0],
    ];
    let len = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt();
    if len > 0.0 {
        [n[0] / len, n[1] / len, n[2] / len]
    } else {
        [0.0; 3]
    }
}

/// Builds an indexed mesh, merging vertices with bit-identical coordinates.
#[derive(Default)]
struct Builder {
    mesh: Mesh,
    index: HashMap<[u32; 3], u32>,
}

impl Builder {
    fn vertex(&mut self, v: [f32; 3]) -> u32 {
        let key = v.map(f32::to_bits);
        let next = self.mesh.vertices.len() as u32;
        *self.index.entry(key).or_insert_with(|| {
            self.mesh.vertices.push(v.map(f64::from));
            next
        })
    }

    fn triangle(&mut self, a: [f32; 3], b: [f32; 3], c: [f32; 3]) {
        let t = [self.vertex(a), self.vertex(b), self.vertex(c)];
        // drop degenerate triangles (two identical corners)
        if t[0] != t[1] && t[1] != t[2] && t[0] != t[2] {
            self.mesh.triangles.push(t);
        }
    }
}

/// Parse an STL file (binary or ASCII).
pub fn parse_stl(bytes: &[u8], limits: Limits) -> Result<Mesh, MeshError> {
    if bytes.len() > limits.max_bytes {
        return Err(MeshError::TooLarge {
            size: bytes.len(),
            limit: limits.max_bytes,
        });
    }
    let mesh = if is_binary_stl(bytes) {
        parse_binary(bytes, limits)?
    } else {
        parse_ascii(bytes, limits)?
    };
    if mesh.triangles.is_empty() {
        return Err(MeshError::Empty);
    }
    Ok(mesh)
}

fn is_binary_stl(bytes: &[u8]) -> bool {
    if bytes.len() < 84 {
        return false;
    }
    let n = u32::from_le_bytes([bytes[80], bytes[81], bytes[82], bytes[83]]) as usize;
    // Many binary files start with "solid" in the header, so trust the size formula first.
    n.checked_mul(50).and_then(|x| x.checked_add(84)) == Some(bytes.len())
        || !bytes.starts_with(b"solid")
}

fn parse_binary(bytes: &[u8], limits: Limits) -> Result<Mesh, MeshError> {
    if bytes.len() < 84 {
        return Err(MeshError::Malformed("shorter than an STL header".into()));
    }
    let n = u32::from_le_bytes([bytes[80], bytes[81], bytes[82], bytes[83]]) as usize;
    if n > limits.max_triangles {
        return Err(MeshError::TooManyTriangles {
            count: n,
            limit: limits.max_triangles,
        });
    }
    let expected = 84 + n * 50;
    if bytes.len() < expected {
        return Err(MeshError::Malformed(format!(
            "declares {n} triangles but is truncated"
        )));
    }
    let f = |o: usize| f32::from_le_bytes([bytes[o], bytes[o + 1], bytes[o + 2], bytes[o + 3]]);
    let mut b = Builder::default();
    b.mesh.triangles.reserve(n);
    for i in 0..n {
        let o = 84 + i * 50 + 12; // skip the normal, we recompute orientation-free data
        let v = |k: usize| [f(o + k * 12), f(o + k * 12 + 4), f(o + k * 12 + 8)];
        let (a, c, d) = (v(0), v(1), v(2));
        if [a, c, d].iter().flatten().any(|x| !x.is_finite()) {
            return Err(MeshError::Malformed(format!(
                "triangle {i} has a non-finite coordinate"
            )));
        }
        b.triangle(a, c, d);
    }
    Ok(b.mesh)
}

fn parse_ascii(bytes: &[u8], limits: Limits) -> Result<Mesh, MeshError> {
    let text =
        std::str::from_utf8(bytes).map_err(|_| MeshError::Malformed("not valid text".into()))?;
    let mut b = Builder::default();
    let mut corners: Vec<[f32; 3]> = Vec::with_capacity(3);
    for (line_no, line) in text.lines().enumerate() {
        let mut it = line.split_whitespace();
        if it.next() != Some("vertex") {
            continue;
        }
        let mut v = [0f32; 3];
        for x in &mut v {
            *x = it
                .next()
                .and_then(|s| s.parse::<f32>().ok())
                .filter(|x| x.is_finite())
                .ok_or_else(|| {
                    MeshError::Malformed(format!("bad vertex on line {}", line_no + 1))
                })?;
        }
        corners.push(v);
        if corners.len() == 3 {
            if b.mesh.triangles.len() >= limits.max_triangles {
                return Err(MeshError::TooManyTriangles {
                    count: b.mesh.triangles.len() + 1,
                    limit: limits.max_triangles,
                });
            }
            b.triangle(corners[0], corners[1], corners[2]);
            corners.clear();
        }
    }
    if !corners.is_empty() {
        return Err(MeshError::Malformed(
            "a facet has fewer than three vertices".into(),
        ));
    }
    Ok(b.mesh)
}

/// Simple primitive meshes for tests, fixtures and calibration models.
pub mod primitives {
    use super::Mesh;

    /// Axis-aligned box from `min` to `max`, outward-facing.
    #[must_use]
    pub fn cuboid(min: [f64; 3], max: [f64; 3]) -> Mesh {
        let [x0, y0, z0] = min;
        let [x1, y1, z1] = max;
        let vertices = vec![
            [x0, y0, z0],
            [x1, y0, z0],
            [x1, y1, z0],
            [x0, y1, z0],
            [x0, y0, z1],
            [x1, y0, z1],
            [x1, y1, z1],
            [x0, y1, z1],
        ];
        let triangles = vec![
            [0, 2, 1],
            [0, 3, 2], // bottom
            [4, 5, 6],
            [4, 6, 7], // top
            [0, 1, 5],
            [0, 5, 4], // front
            [1, 2, 6],
            [1, 6, 5], // right
            [2, 3, 7],
            [2, 7, 6], // back
            [3, 0, 4],
            [3, 4, 7], // left
        ];
        Mesh {
            vertices,
            triangles,
        }
    }

    /// A tube (cylinder with a coaxial hole) around the z axis, `sides` facets.
    #[must_use]
    pub fn tube(r_outer: f64, r_inner: f64, height: f64, sides: usize) -> Mesh {
        let ring = |r: f64, z: f64| -> Vec<[f64; 3]> {
            (0..sides)
                .map(|i| {
                    let a = std::f64::consts::TAU * i as f64 / sides as f64;
                    [r * a.cos(), r * a.sin(), z]
                })
                .collect()
        };
        let mut vertices = Vec::new();
        for (r, z) in [
            (r_outer, 0.0),
            (r_outer, height),
            (r_inner, 0.0),
            (r_inner, height),
        ] {
            vertices.extend(ring(r, z));
        }
        let (ob, ot, ib, it) = (0, sides, 2 * sides, 3 * sides);
        let mut triangles = Vec::new();
        for i in 0..sides {
            let j = (i + 1) % sides;
            let q = |a: usize, b: usize, c: usize| [a as u32, b as u32, c as u32];
            triangles.push(q(ob + i, ob + j, ot + j)); // outer wall
            triangles.push(q(ob + i, ot + j, ot + i));
            triangles.push(q(ib + j, ib + i, it + i)); // inner wall (faces inwards)
            triangles.push(q(ib + j, it + i, it + j));
            triangles.push(q(ot + i, ot + j, it + j)); // top ring
            triangles.push(q(ot + i, it + j, it + i));
            triangles.push(q(ob + j, ob + i, ib + i)); // bottom ring
            triangles.push(q(ob + j, ib + i, ib + j));
        }
        Mesh {
            vertices,
            triangles,
        }
    }
}

#[cfg(test)]
#[allow(clippy::float_cmp)]
mod tests {
    use super::*;

    #[test]
    fn binary_round_trip_keeps_a_closed_cube() {
        let cube = primitives::cuboid([0.0; 3], [20.0, 20.0, 20.0]);
        let parsed = parse_stl(&cube.to_binary_stl(), Limits::default()).unwrap();
        assert_eq!(parsed.triangles.len(), 12);
        assert_eq!(parsed.vertices.len(), 8, "identical corners are merged");
        assert!((parsed.closedness() - 1.0).abs() < 1e-12);
        assert!((parsed.volume() - 8000.0).abs() < 1e-6);
    }

    #[test]
    fn tube_volume_matches_the_polygonal_annulus() {
        let tube = primitives::tube(10.0, 5.0, 10.0, 64);
        let poly_area = |r: f64| 0.5 * 64.0 * r * r * (std::f64::consts::TAU / 64.0).sin();
        let expected = (poly_area(10.0) - poly_area(5.0)) * 10.0;
        assert!(
            (tube.volume() - expected).abs() < 1e-6,
            "{} vs {expected}",
            tube.volume()
        );
        assert!((tube.closedness() - 1.0).abs() < 1e-12);
    }

    #[test]
    fn parses_ascii_stl() {
        let text = "solid t\nfacet normal 0 0 1\n outer loop\n  vertex 0 0 0\n  vertex 1 0 0\n  vertex 0 1 0\n endloop\nendfacet\nendsolid t\n";
        let mesh = parse_stl(text.as_bytes(), Limits::default()).unwrap();
        assert_eq!(mesh.triangles.len(), 1);
    }

    #[test]
    fn binary_file_whose_header_starts_with_solid_is_still_binary() {
        let mut bytes = primitives::cuboid([0.0; 3], [1.0; 3]).to_binary_stl();
        bytes[..5].copy_from_slice(b"solid");
        assert_eq!(
            parse_stl(&bytes, Limits::default())
                .unwrap()
                .triangles
                .len(),
            12
        );
    }

    #[test]
    fn truncated_binary_is_rejected_not_panicking() {
        let bytes = primitives::cuboid([0.0; 3], [1.0; 3]).to_binary_stl();
        let mut cut = bytes[..200].to_vec();
        cut[..5].copy_from_slice(b"xxxxx");
        assert!(matches!(
            parse_stl(&cut, Limits::default()),
            Err(MeshError::Malformed(_))
        ));
    }

    #[test]
    fn limits_are_checked_before_parsing() {
        let bytes = primitives::cuboid([0.0; 3], [1.0; 3]).to_binary_stl();
        let limits = Limits {
            max_bytes: 100,
            max_triangles: 10,
        };
        assert!(matches!(
            parse_stl(&bytes, limits),
            Err(MeshError::TooLarge { .. })
        ));
        let limits = Limits {
            max_bytes: 10_000,
            max_triangles: 10,
        };
        assert!(matches!(
            parse_stl(&bytes, limits),
            Err(MeshError::TooManyTriangles { count: 12, .. })
        ));
    }

    #[test]
    fn non_finite_coordinates_are_rejected() {
        let mut bytes = primitives::cuboid([0.0; 3], [1.0; 3]).to_binary_stl();
        bytes[84 + 12..84 + 16].copy_from_slice(&f32::NAN.to_le_bytes());
        assert!(matches!(
            parse_stl(&bytes, Limits::default()),
            Err(MeshError::Malformed(_))
        ));
    }

    #[test]
    fn place_on_bed_centres_and_grounds_the_model() {
        let mut cube = primitives::cuboid([-5.0, 3.0, 7.0], [5.0, 13.0, 17.0]);
        cube.place_on_bed(125.0, 105.0);
        let bb = cube.bounding_box().unwrap();
        assert_eq!(bb.min, [120.0, 100.0, 0.0]);
        assert_eq!(bb.max, [130.0, 110.0, 10.0]);
    }
}
