//! Converts Cincel scene space (right-handed, Z up, scene units) to glTF space (right-handed, Y up,
//! +Z toward the viewer, meters).
//!
//! The mapping (x, y, z) -> (x, z, -y) is a proper rotation (determinant +1), so triangle winding and
//! outward normals survive unchanged. It is baked into vertex data rather than a root-node rotation so
//! every importer sees identity transforms.

/// Converts a scene-space point in scene units to a glTF-space point in meters.
pub(crate) fn scene_point_to_gltf(point: [f64; 3], meters_per_unit: f64) -> [f32; 3] {
    let [x, y, z] = point.map(|component| component * meters_per_unit);
    [x as f32, z as f32, -y as f32]
}

/// Converts a scene-space direction (such as a unit normal) to glTF space; lengths are unchanged.
pub(crate) fn scene_direction_to_gltf(direction: [f32; 3]) -> [f32; 3] {
    let [x, y, z] = direction;
    [x, z, -y]
}

#[cfg(test)]
mod tests {
    use super::*;

    const MILLIMETER_IN_METERS: f64 = 0.001;

    #[test]
    fn scene_up_becomes_gltf_up() {
        assert_eq!(scene_direction_to_gltf([0.0, 0.0, 1.0]), [0.0, 1.0, 0.0]);
    }

    #[test]
    fn scene_front_faces_the_gltf_viewer() {
        // The front view looks along +Y, so the front face points to -Y, which glTF calls +Z.
        assert_eq!(scene_direction_to_gltf([0.0, -1.0, 0.0]), [0.0, 0.0, 1.0]);
    }

    #[test]
    fn points_are_scaled_to_meters() {
        assert_eq!(scene_point_to_gltf([1.0, 2.0, 3.0], MILLIMETER_IN_METERS), [0.001, 0.003, -0.002]);
    }
}
