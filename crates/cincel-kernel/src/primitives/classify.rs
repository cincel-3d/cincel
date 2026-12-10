//! Per-triangle normal and centroid of a manifold mesh, the evidence used to assign face roles.

use manifold_rust::manifold::Manifold;

const NO_NORMALS: i32 = -1;

pub(crate) struct TriangleSample {
    pub normal: [f64; 3],
    pub centroid: [f64; 3],
}

pub(crate) type MeshArrays = (Vec<[f64; 3]>, Vec<[u32; 3]>, Vec<TriangleSample>);

pub(crate) fn samples_of(manifold: &Manifold) -> MeshArrays {
    let mesh = manifold.get_mesh_glp::<f64, u32>(NO_NORMALS);
    let stride = mesh.num_prop as usize;
    let positions: Vec<[f64; 3]> =
        mesh.vert_properties.chunks_exact(stride).map(|vertex| [vertex[0], vertex[1], vertex[2]]).collect();
    let triangles: Vec<[u32; 3]> = mesh.tri_verts.as_chunks::<3>().0.to_vec();
    let samples = triangles.iter().map(|triangle| sample(&positions, triangle)).collect();
    (positions, triangles, samples)
}

fn sample(positions: &[[f64; 3]], triangle: &[u32; 3]) -> TriangleSample {
    let [a, b, c] = triangle.map(|vertex| positions[vertex as usize]);
    let edge_ab = [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
    let edge_ac = [c[0] - a[0], c[1] - a[1], c[2] - a[2]];
    let normal = [
        edge_ab[1] * edge_ac[2] - edge_ab[2] * edge_ac[1],
        edge_ab[2] * edge_ac[0] - edge_ab[0] * edge_ac[2],
        edge_ab[0] * edge_ac[1] - edge_ab[1] * edge_ac[0],
    ];
    let length = (normal[0] * normal[0] + normal[1] * normal[1] + normal[2] * normal[2]).sqrt().max(f64::MIN_POSITIVE);
    TriangleSample {
        normal: normal.map(|component| component / length),
        centroid: [0, 1, 2].map(|axis| (a[axis] + b[axis] + c[axis]) / 3.0),
    }
}
