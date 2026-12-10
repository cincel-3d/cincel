//! Convex hulls of point sets, for collision shapes: manifold's quickhull, returned as plain triangles.

use crate::solid::Solid;
use manifold_rust::linalg::Vec3;
use manifold_rust::manifold::Manifold;

/// A closed convex mesh and its volume, in the points' own units and axes.
#[derive(Debug, Clone, PartialEq)]
pub struct ConvexMesh {
    pub positions: Vec<[f64; 3]>,
    pub triangles: Vec<[u32; 3]>,
    pub volume: f64,
}

/// The convex hull of `points`; empty when they are fewer than four or all on one plane.
pub fn convex_hull(points: &[[f64; 3]]) -> ConvexMesh {
    let vectors: Vec<Vec3> = points.iter().map(|point| Vec3::new(point[0], point[1], point[2])).collect();
    let hull = Manifold::hull(&vectors);
    let mesh = hull.get_mesh_glp::<f64, u32>(-1);
    let stride = mesh.num_prop as usize;
    let positions = mesh.vert_properties.chunks_exact(stride).map(|vertex| [vertex[0], vertex[1], vertex[2]]).collect();
    let triangles = mesh.tri_verts.as_chunks::<3>().0.to_vec();
    ConvexMesh { positions, triangles, volume: hull.volume() }
}

impl Solid {
    /// Every vertex of the solid, for hulls and decompositions that only need points.
    pub fn vertex_positions(&self) -> Vec<[f64; 3]> {
        let mesh = self.manifold().get_mesh_glp::<f64, u32>(-1);
        let stride = mesh.num_prop as usize;
        mesh.vert_properties.chunks_exact(stride).map(|vertex| [vertex[0], vertex[1], vertex[2]]).collect()
    }
}
