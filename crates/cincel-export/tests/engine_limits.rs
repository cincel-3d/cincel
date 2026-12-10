//! Engine limits: a part past the triangle limit is split into compact primitives that together
//! hold every triangle once, and coordinates can be written in another unit (Roblox studs).

#[path = "../examples/shapes/mod.rs"]
#[allow(dead_code, reason = "shared test shapes; this file uses only some")]
mod shapes;

use cincel_export::{ExportError, GlbOptions, write_glb};
use cincel_scene::Scene;

const STUD_IN_METERS: f64 = 0.28;

fn ball_scene() -> Scene {
    Scene { units: Default::default(), parts: vec![shapes::sphere("ball", 50.0, 32, 64)] }
}

#[test]
fn a_part_over_the_limit_becomes_several_primitives_of_one_mesh() {
    let scene = ball_scene();
    let total = scene.parts[0].mesh.triangles.len();
    let options = GlbOptions { triangle_limit: Some(1000), ..Default::default() };
    let gltf = gltf::Gltf::from_slice(&write_glb(&scene, &options).unwrap().bytes).unwrap();
    let blob = gltf.blob.as_deref().unwrap();
    let mesh = gltf.meshes().next().unwrap();
    let counts: Vec<usize> = mesh
        .primitives()
        .map(|primitive| primitive.reader(|_| Some(blob)).read_indices().unwrap().into_u32().count() / 3)
        .collect();
    assert_eq!(counts.len(), total.div_ceil(1000), "{counts:?}");
    assert!(counts.iter().all(|count| *count <= 1000), "{counts:?}");
    assert_eq!(counts.iter().sum::<usize>(), total);
    // Chunks are compact: each spans clearly less than the whole ball along some axis.
    for primitive in mesh.primitives() {
        let bounds = primitive.bounding_box();
        let spans = [0, 1, 2].map(|axis| bounds.max[axis] - bounds.min[axis]);
        assert!(spans.iter().any(|span| *span < 0.08), "{spans:?}");
    }
}

#[test]
fn coordinates_can_be_written_in_studs() {
    let options = GlbOptions { file_unit_meters: Some(STUD_IN_METERS), ..Default::default() };
    let gltf = gltf::Gltf::from_slice(&write_glb(&ball_scene(), &options).unwrap().bytes).unwrap();
    let top = gltf.meshes().next().unwrap().primitives().next().unwrap().bounding_box().max[1];
    let expected = (0.05 / STUD_IN_METERS) as f32;
    assert!((top - expected).abs() < 1e-5, "{top} vs {expected}");
    let error =
        write_glb(&ball_scene(), &GlbOptions { file_unit_meters: Some(0.0), ..Default::default() }).unwrap_err();
    assert_eq!(error, ExportError::InvalidFileUnit { meters: 0.0 });
}
