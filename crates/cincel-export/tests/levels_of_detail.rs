//! Levels of detail: a smooth sphere gets lighter MSFT_lod levels kept out of the scene and linked
//! from the full mesh, a box (nothing to drop) gets none, and bad ratios are refused.

#[path = "../examples/shapes/mod.rs"]
#[allow(dead_code, reason = "shared test shapes; this file uses only some")]
mod shapes;

use cincel_export::{ExportError, GlbOptions, write_glb};
use cincel_scene::{Material, Part, Scene};

const RADIUS: f64 = 50.0;

fn sphere() -> Part {
    shapes::sphere("ball", RADIUS, 32, 64)
}

/// The GLB's JSON chunk, read raw so vendor extensions are visible.
fn document_json(bytes: &[u8]) -> serde_json::Value {
    let length = u32::from_le_bytes(bytes[12..16].try_into().unwrap()) as usize;
    serde_json::from_slice(&bytes[20..20 + length]).unwrap()
}

fn scene() -> Scene {
    let crate_box = shapes::cuboid("crate", [100.0, 0.0, 0.0], [40.0, 40.0, 40.0], Material::default());
    Scene { units: Default::default(), parts: vec![sphere(), crate_box] }
}

#[test]
fn a_sphere_gets_lighter_levels_linked_by_msft_lod_and_a_box_gets_none() {
    let options = GlbOptions { lod_ratios: vec![0.5, 0.25, 0.1], ..Default::default() };
    let glb = write_glb(&scene(), &options).unwrap();
    let [ball, crate_box] = glb.level_triangles.as_slice() else { panic!("two parts") };
    assert_eq!(crate_box.len(), 1, "a box cannot lose triangles");
    assert_eq!(ball.len(), 4, "{ball:?}");
    for (level, ratio) in ball[1..].iter().zip([0.5, 0.25, 0.1]) {
        let share = *level as f64 / ball[0] as f64;
        assert!((share - ratio).abs() < 0.05, "level {level} of {} is not {ratio}", ball[0]);
    }

    let gltf = gltf::Gltf::from_slice(&glb.bytes).unwrap();
    assert!(gltf.extensions_used().any(|name| name == "MSFT_lod"));
    assert!(!gltf.extensions_required().any(|name| name == "MSFT_lod"), "loaders without it must still open the file");
    let scene_nodes: Vec<_> =
        gltf.scenes().next().unwrap().nodes().map(|node| node.name().unwrap().to_owned()).collect();
    assert_eq!(scene_nodes, ["ball", "crate"], "lower levels stay out of the scene");
    let document = document_json(&glb.bytes);
    let nodes = document["nodes"].as_array().unwrap();
    let base = nodes.iter().find(|node| node["name"] == "ball").unwrap();
    let ids = base["extensions"]["MSFT_lod"]["ids"].as_array().unwrap();
    let names: Vec<_> = ids.iter().map(|id| nodes[id.as_u64().unwrap() as usize]["name"].as_str().unwrap()).collect();
    assert_eq!(names, ["ball_LOD1", "ball_LOD2", "ball_LOD3"]);
    let coverage: Vec<f64> =
        base["extras"]["MSFT_screencoverage"].as_array().unwrap().iter().map(|value| value.as_f64().unwrap()).collect();
    assert_eq!(coverage.len(), 4);
    assert!(coverage.windows(2).all(|pair| pair[1] <= pair[0]) && coverage[3] == 0.0, "{coverage:?}");
}

#[test]
fn lower_levels_stay_on_the_sphere() {
    let glb = write_glb(&scene(), &GlbOptions { lod_ratios: vec![0.25], ..Default::default() }).unwrap();
    let gltf = gltf::Gltf::from_slice(&glb.bytes).unwrap();
    let blob = gltf.blob.as_deref().unwrap();
    let mesh = gltf.meshes().find(|mesh| mesh.name() == Some("ball_LOD1")).unwrap();
    let primitive = mesh.primitives().next().unwrap();
    let reader = primitive.reader(|_| Some(blob));
    let meters = RADIUS * 0.001;
    for position in reader.read_positions().unwrap() {
        let radius = position.iter().map(|value| f64::from(*value).powi(2)).sum::<f64>().sqrt();
        assert!((radius - meters).abs() < 1e-6, "simplification keeps original vertices, got radius {radius}");
    }
}

#[test]
fn ratios_must_shrink_and_stay_between_zero_and_one() {
    for ratios in [vec![0.5, 0.6], vec![1.0], vec![0.0], vec![0.9, 0.8, 0.7, 0.6, 0.5]] {
        let error = write_glb(&scene(), &GlbOptions { lod_ratios: ratios.clone(), ..Default::default() }).unwrap_err();
        assert_eq!(error, ExportError::InvalidLevelsOfDetail { ratios });
    }
}
