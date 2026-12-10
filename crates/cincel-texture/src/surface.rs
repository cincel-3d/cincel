//! Shading normals per triangle corner, read from the same hard/soft split the exporter and the
//! renderer use, so paint follows the surface the engine will show.

use cincel_scene::{Part, shade};

/// Unit normal of each corner of each triangle of `part`.
pub fn corner_normals(part: &Part) -> Vec<[[f64; 3]; 3]> {
    let shaded = shade(&part.mesh, &part.faces);
    shaded
        .triangles
        .iter()
        .map(|triangle| triangle.map(|vertex| shaded.normals[vertex as usize].map(f64::from)))
        .collect()
}

/// Barycentric blend of three corner values.
pub fn blend(values: [[f64; 3]; 3], weights: [f64; 3]) -> [f64; 3] {
    std::array::from_fn(|axis| {
        values[0][axis] * weights[0] + values[1][axis] * weights[1] + values[2][axis] * weights[2]
    })
}

pub fn normalized(vector: [f64; 3]) -> [f64; 3] {
    let length = (vector[0] * vector[0] + vector[1] * vector[1] + vector[2] * vector[2]).sqrt().max(f64::MIN_POSITIVE);
    vector.map(|component| component / length)
}
