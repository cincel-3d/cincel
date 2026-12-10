//! Converts manifold-rust solids into the validator's plain mesh, welding split vertices.

use crate::mesh_check::TriMesh;
use manifold_rust::manifold::Manifold;

/// Manifold's "no normals requested" marker for mesh export.
const NO_NORMAL_PROPERTY: i32 = -1;

pub fn to_tri_mesh(solid: &Manifold) -> TriMesh {
    let mesh = solid.get_mesh_glp::<f64, u32>(NO_NORMAL_PROPERTY);
    let stride = mesh.num_prop as usize;
    let vertex_count = mesh.vert_properties.len() / stride;

    // Manifold may duplicate a position to carry different properties; topology must see one vertex.
    let mut canonical: Vec<u32> = (0..vertex_count as u32).collect();
    for (&from, &to) in mesh.merge_from_vert.iter().zip(&mesh.merge_to_vert) {
        canonical[from as usize] = to;
    }

    let positions = (0..vertex_count)
        .map(|vertex| {
            let base = vertex * stride;
            [mesh.vert_properties[base], mesh.vert_properties[base + 1], mesh.vert_properties[base + 2]]
        })
        .collect();
    let triangles = mesh
        .tri_verts
        .as_chunks::<3>()
        .0
        .iter()
        .map(|corners| [canonical[corners[0] as usize], canonical[corners[1] as usize], canonical[corners[2] as usize]])
        .collect();
    TriMesh { positions, triangles }
}
