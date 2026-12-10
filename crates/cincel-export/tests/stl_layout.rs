//! Checks the binary STL layout byte by byte: header, triangle count, file size, scene units and Z up,
//! and facet normals that point out of the solid.

#[path = "../examples/shapes/mod.rs"]
mod shapes;

use cincel_export::{ExportError, write_stl};
use cincel_scene::{Material, Scene, Units};

const HEADER_LENGTH: usize = 80;
const FACET_START: usize = 84;
const FACET_LENGTH: usize = 50;
const UNIT_LENGTH_TOLERANCE: f32 = 1e-6;

fn read_f32_triple(bytes: &[u8], offset: usize) -> [f32; 3] {
    [0, 1, 2].map(|axis| {
        let start = offset + 4 * axis;
        f32::from_le_bytes(bytes[start..start + 4].try_into().unwrap())
    })
}

/// Normal and corners of facet `index`.
fn facet(stl: &[u8], index: usize) -> ([f32; 3], [[f32; 3]; 3]) {
    let offset = FACET_START + FACET_LENGTH * index;
    let corners = [1, 2, 3].map(|corner| read_f32_triple(stl, offset + 12 * corner));
    (read_f32_triple(stl, offset), corners)
}

fn triangle_count(scene: &Scene) -> usize {
    scene.parts.iter().map(|part| part.mesh.triangles.len()).sum()
}

#[test]
fn size_is_header_plus_fifty_bytes_per_triangle() {
    let scene = shapes::two_part_scene();
    let stl = write_stl(&scene).unwrap();
    let triangles = triangle_count(&scene);
    assert_eq!(stl.len(), 84 + 50 * triangles);
    assert_eq!(u32::from_le_bytes(stl[80..84].try_into().unwrap()) as usize, triangles);
}

#[test]
fn header_mentions_cincel_and_the_unit() {
    let stl = write_stl(&shapes::two_part_scene()).unwrap();
    let header = String::from_utf8_lossy(&stl[..HEADER_LENGTH]);
    assert!(header.starts_with("Cincel"), "{header}");
    assert!(header.contains("units: mm"), "{header}");
}

#[test]
fn coordinates_stay_in_scene_units_and_z_up() {
    let stl = write_stl(&shapes::two_part_scene()).unwrap();
    let (_, corners) = facet(&stl, 0);
    // The base's first triangle starts at its minimum corner, unconverted.
    assert_eq!(corners[0], shapes::BASE_MINIMUM.map(|component| component as f32));
}

#[test]
fn facet_normals_are_unit_and_point_out_of_the_box() {
    let box_center = [0, 1, 2].map(|axis| (shapes::BASE_MINIMUM[axis] + shapes::BASE_SIZE[axis] / 2.0) as f32);
    let solid = shapes::cuboid("box", shapes::BASE_MINIMUM, shapes::BASE_SIZE, Material::default());
    let scene = Scene { units: Units::Millimeter, parts: vec![solid] };
    let stl = write_stl(&scene).unwrap();
    for index in 0..triangle_count(&scene) {
        let (normal, corners) = facet(&stl, index);
        let centroid = [0, 1, 2].map(|axis| corners.iter().map(|corner| corner[axis]).sum::<f32>() / 3.0);
        let outward = [0, 1, 2].map(|axis| centroid[axis] - box_center[axis]);
        let length = normal.iter().map(|component| component * component).sum::<f32>().sqrt();
        assert!((length - 1.0).abs() < UNIT_LENGTH_TOLERANCE, "facet {index} normal {normal:?}");
        assert!((0..3).map(|axis| normal[axis] * outward[axis]).sum::<f32>() > 0.0, "facet {index} points inward");
    }
}

#[test]
fn empty_scene_is_rejected() {
    assert_eq!(write_stl(&Scene::default()), Err(ExportError::EmptyScene));
}
