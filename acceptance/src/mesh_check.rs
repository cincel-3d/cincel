//! Independent mesh validator: judges kernel output without trusting the kernel's own checks.
//! A mesh passes only if it is closed, edge-manifold and consistently oriented.

use std::collections::HashMap;

/// Plain indexed triangle mesh in f64, the common currency between kernels under test.
pub struct TriMesh {
    pub positions: Vec<[f64; 3]>,
    pub triangles: Vec<[u32; 3]>,
}

#[derive(Debug, Default, Clone, PartialEq)]
pub struct MeshReport {
    pub triangle_count: usize,
    /// Directed edges with no opposite partner: holes in the surface.
    pub open_edges: usize,
    /// Directed edges used by more than one triangle, or with several partners.
    pub non_manifold_edges: usize,
    pub degenerate_triangles: usize,
    pub volume: f64,
}

impl MeshReport {
    pub fn is_valid_solid(&self) -> bool {
        self.open_edges == 0 && self.non_manifold_edges == 0
    }
}

/// Twice the squared area below which a triangle counts as degenerate, relative to the mesh scale.
const DEGENERATE_RELATIVE_AREA: f64 = 1e-14;

pub fn inspect(mesh: &TriMesh) -> MeshReport {
    let mut directed_edge_uses: HashMap<(u32, u32), u32> = HashMap::new();
    for triangle in &mesh.triangles {
        for corner in 0..3 {
            let edge = (triangle[corner], triangle[(corner + 1) % 3]);
            *directed_edge_uses.entry(edge).or_default() += 1;
        }
    }

    let mut report = MeshReport { triangle_count: mesh.triangles.len(), ..Default::default() };
    for (&(from, to), &uses) in &directed_edge_uses {
        let reverse_uses = directed_edge_uses.get(&(to, from)).copied().unwrap_or(0);
        if uses > 1 || reverse_uses > 1 {
            report.non_manifold_edges += 1;
        } else if reverse_uses == 0 {
            report.open_edges += 1;
        }
    }

    let scale = bounding_scale(&mesh.positions);
    for triangle in &mesh.triangles {
        let [a, b, c] = triangle.map(|index| mesh.positions[index as usize]);
        let doubled_area = length(cross(sub(b, a), sub(c, a)));
        if doubled_area <= DEGENERATE_RELATIVE_AREA * scale * scale {
            report.degenerate_triangles += 1;
        }
        report.volume += dot(a, cross(b, c)) / 6.0;
    }
    report
}

fn bounding_scale(positions: &[[f64; 3]]) -> f64 {
    let mut largest = 0.0_f64;
    for position in positions {
        for coordinate in position {
            largest = largest.max(coordinate.abs());
        }
    }
    largest.max(1.0)
}

fn sub(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

fn cross(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}

fn dot(a: [f64; 3], b: [f64; 3]) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn length(a: [f64; 3]) -> f64 {
    dot(a, a).sqrt()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn unit_tetrahedron() -> TriMesh {
        TriMesh {
            positions: vec![[0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]],
            triangles: vec![[0, 2, 1], [0, 1, 3], [0, 3, 2], [1, 2, 3]],
        }
    }

    #[test]
    fn closed_tetrahedron_is_valid_with_exact_volume() {
        let report = inspect(&unit_tetrahedron());
        assert!(report.is_valid_solid(), "{report:?}");
        assert!((report.volume - 1.0 / 6.0).abs() < 1e-15);
    }

    #[test]
    fn missing_face_is_reported_as_open() {
        let mut mesh = unit_tetrahedron();
        mesh.triangles.pop();
        assert_eq!(inspect(&mesh).open_edges, 3);
    }

    #[test]
    fn duplicated_face_is_reported_as_non_manifold() {
        let mut mesh = unit_tetrahedron();
        mesh.triangles.push([1, 2, 3]);
        assert!(inspect(&mesh).non_manifold_edges > 0);
    }
}
