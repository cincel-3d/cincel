//! Catmull–Clark against known behaviour: a cube shrinks inside its cage symmetrically, a fully
//! creased cube keeps its shape, and a crease ring keeps a flat top.

use cincel_subdivide::{PolygonMesh, edge_key, from_triangles, subdivide_once, to_limit_surface};
use std::collections::HashSet;

/// A unit cube from -1 to 1 as triangles, outward winding, one group per side.
fn cube_triangles() -> (Vec<[f64; 3]>, Vec<[u32; 3]>, Vec<u32>) {
    let positions = (0..8).map(|i| [0, 1, 2].map(|axis| if i >> axis & 1 == 1 { 1.0 } else { -1.0 })).collect();
    let quads = [[0, 2, 3, 1], [4, 5, 7, 6], [0, 1, 5, 4], [2, 6, 7, 3], [0, 4, 6, 2], [1, 3, 7, 5]];
    let mut triangles = Vec::new();
    let mut groups = Vec::new();
    for (side, [a, b, c, d]) in quads.into_iter().enumerate() {
        triangles.extend([[a, b, c], [a, c, d]]);
        groups.extend([side as u32; 2]);
    }
    (positions, triangles, groups)
}

fn subdivided(mesh: PolygonMesh, levels: usize) -> PolygonMesh {
    to_limit_surface(&(0..levels).fold(mesh, |mesh, _| subdivide_once(&mesh)))
}

fn extent(mesh: &PolygonMesh, axis: usize) -> (f64, f64) {
    mesh.positions
        .iter()
        .fold((f64::INFINITY, f64::NEG_INFINITY), |(low, high), p| (low.min(p[axis]), high.max(p[axis])))
}

#[test]
fn a_triangulated_cube_is_rebuilt_as_six_quads() {
    let (positions, triangles, groups) = cube_triangles();
    let cage = from_triangles(&positions, &triangles, &groups, HashSet::new());
    assert_eq!(cage.faces.len(), 6);
    assert!(cage.faces.iter().all(|face| face.len() == 4));
}

#[test]
fn a_smooth_cube_stays_inside_its_cage_and_symmetric() {
    let (positions, triangles, groups) = cube_triangles();
    let result = subdivided(from_triangles(&positions, &triangles, &groups, HashSet::new()), 4);
    for axis in 0..3 {
        let (low, high) = extent(&result, axis);
        assert!(high < 1.0 && high > 0.5, "axis {axis}: {high}");
        assert!((low + high).abs() < 1e-9, "axis {axis} is symmetric: {low} {high}");
    }
    assert_eq!(result.faces.len(), 6 * 4usize.pow(4));
}

#[test]
fn creasing_every_edge_keeps_the_cube() {
    let (positions, triangles, groups) = cube_triangles();
    let cage = from_triangles(&positions, &triangles, &groups, HashSet::new());
    let creases = cage.faces.iter().flat_map(|face| (0..4).map(|i| edge_key(face[i], face[(i + 1) % 4]))).collect();
    let result = subdivided(PolygonMesh { creases, ..cage }, 3);
    for point in &result.positions {
        let on_side = point.iter().any(|value| (value.abs() - 1.0).abs() < 1e-9);
        assert!(on_side, "{point:?} left the cube surface");
    }
}

#[test]
fn a_creased_top_rim_stays_a_flat_square() {
    let (positions, triangles, groups) = cube_triangles();
    let cage = from_triangles(&positions, &triangles, &groups, HashSet::new());
    let rim: HashSet<_> = [(4, 5), (5, 7), (7, 6), (6, 4)].into_iter().map(|(a, b)| edge_key(a, b)).collect();
    let result = subdivided(PolygonMesh { creases: rim, ..cage }, 3);
    let (_, top) = extent(&result, 2);
    assert!((top - 1.0).abs() < 1e-9, "the creased rim keeps z = 1: {top}");
    // Rim corners have two creases: crease vertices, which a cubic B-spline rounds inward.
    let corner = result
        .positions
        .iter()
        .filter(|p| (p[2] - 1.0).abs() < 1e-9)
        .map(|p| p[0].abs().max(p[1].abs()))
        .fold(0.0, f64::max);
    assert!(corner < 1.0 && corner > 0.6, "{corner}");
}
