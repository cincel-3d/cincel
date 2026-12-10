//! Reads our GLB output back with the independent `gltf` crate and checks what importers will see:
//! names, identity transforms, Y-up meter positions, unit outward normals, index widths and materials.

#[path = "../examples/shapes/mod.rs"]
mod shapes;

use cincel_export::{GlbOptions, write_glb};
use cincel_scene::{Material, Part, PartPaint, Scene, ScenePaint, Texture, TriangleMesh};
use gltf::accessor::DataType;
use gltf::material::AlphaMode;

const POSITION_TOLERANCE: f32 = 1e-7;
const UNIT_LENGTH_TOLERANCE: f32 = 1e-6;
/// Triangles whose three unique vertices just fit, or just overflow, u16 indices (65535 vertices).
const TRIANGLES_AT_U16_LIMIT: u32 = 21_845;

fn export(scene: &Scene) -> gltf::Gltf {
    let bytes = write_glb(scene, &GlbOptions::default()).expect("scene exports").bytes;
    gltf::Gltf::from_slice(&bytes).expect("gltf crate accepts the GLB")
}

fn part_mesh(gltf: &gltf::Gltf, name: &str) -> (Vec<[f32; 3]>, Vec<[f32; 3]>, Vec<u32>) {
    let blob = gltf.blob.as_deref().expect("GLB has a BIN chunk");
    let mesh = gltf.meshes().find(|mesh| mesh.name() == Some(name)).expect("mesh named after the part");
    let primitive = mesh.primitives().next().expect("one primitive");
    let reader = primitive.reader(|_| Some(blob));
    let positions = reader.read_positions().expect("POSITION").collect();
    let normals = reader.read_normals().expect("NORMAL").collect();
    let indices = reader.read_indices().expect("indices").into_u32().collect();
    (positions, normals, indices)
}

fn assert_close(actual: [f32; 3], expected: [f32; 3]) {
    let is_close = (0..3).all(|axis| (actual[axis] - expected[axis]).abs() <= POSITION_TOLERANCE);
    assert!(is_close, "expected {expected:?}, got {actual:?}");
}

#[test]
fn parts_become_named_root_nodes_with_identity_transforms() {
    let gltf = export(&shapes::two_part_scene());
    let scene = gltf.default_scene().expect("default scene");
    let names: Vec<_> = scene.nodes().map(|node| node.name().expect("named node").to_owned()).collect();
    assert_eq!(names, ["base", "knob"]);
    for node in scene.nodes() {
        assert_eq!(node.transform().decomposed(), ([0.0; 3], [0.0, 0.0, 0.0, 1.0], [1.0; 3]));
        assert_eq!(node.mesh().expect("mesh").primitives().count(), 1);
    }
}

#[test]
fn positions_are_y_up_meters_with_exact_bounds() {
    let gltf = export(&shapes::two_part_scene());
    let (positions, _, _) = part_mesh(&gltf, "base");
    // Scene point (1, 2, 3) mm maps to glTF (x, z, -y) in meters.
    assert!(positions.iter().any(|&position| position == [0.001, 0.003, -0.002]));

    let base = gltf.meshes().find(|mesh| mesh.name() == Some("base")).unwrap();
    let bounds = base.primitives().next().unwrap().bounding_box();
    assert_close(bounds.min, [0.001, 0.003, -0.032]);
    assert_close(bounds.max, [0.041, 0.013, -0.002]);
}

#[test]
fn normals_are_unit_length_and_point_outward() {
    let gltf = export(&shapes::two_part_scene());
    for part in ["base", "knob"] {
        let (positions, normals, indices) = part_mesh(&gltf, part);
        assert!(normals.iter().all(|normal| (length(*normal) - 1.0).abs() < UNIT_LENGTH_TOLERANCE));
        for triangle in indices.as_chunks::<3>().0 {
            let corners = [0, 1, 2].map(|corner| positions[triangle[corner] as usize]);
            let winding_normal = cross(subtract(corners[1], corners[0]), subtract(corners[2], corners[0]));
            for &vertex in triangle {
                assert!(dot(winding_normal, normals[vertex as usize]) > 0.0, "normal against winding in {part}");
            }
        }
    }
}

#[test]
fn scene_top_faces_gltf_up() {
    let gltf = export(&shapes::two_part_scene());
    let (positions, normals, _) = part_mesh(&gltf, "base");
    let top_height = positions.iter().map(|position| position[1]).fold(f32::MIN, f32::max);
    let top_vertex = positions.iter().position(|position| position[1] == top_height).unwrap();
    assert_eq!(normals[top_vertex], [0.0, 1.0, 0.0]);
}

#[test]
fn index_width_follows_vertex_count() {
    let index_type = |triangle_count| {
        let gltf = export(&disjoint_triangles(triangle_count));
        let primitive = gltf.meshes().next().unwrap().primitives().next().unwrap();
        primitive.indices().expect("indices").data_type()
    };
    assert_eq!(index_type(12), DataType::U16);
    assert_eq!(index_type(TRIANGLES_AT_U16_LIMIT), DataType::U16);
    assert_eq!(index_type(TRIANGLES_AT_U16_LIMIT + 1), DataType::U32);
}

#[test]
fn materials_are_linear_and_deduplicated() {
    let mut scene = shapes::two_part_scene();
    let mid_gray = Material { base_color: [0.5, 0.5, 0.5, 0.5], metallic: 0.25, roughness: 0.75 };
    scene.parts.iter_mut().for_each(|part| part.material = mid_gray);
    let gltf = export(&scene);
    assert_eq!(gltf.materials().count(), 1);

    let material = gltf.materials().next().unwrap();
    let pbr = material.pbr_metallic_roughness();
    let [red, green, blue, alpha] = pbr.base_color_factor();
    // sRGB 0.5 is linear 0.21404114; alpha is straight coverage and stays 0.5.
    assert!([red, green, blue].iter().all(|channel| (channel - 0.214_041_14).abs() < 1e-6));
    assert_eq!(alpha, 0.5);
    assert_eq!((pbr.metallic_factor(), pbr.roughness_factor()), (0.25, 0.75));
    assert_eq!(material.alpha_mode(), AlphaMode::Blend);
    assert!(!material.double_sided());
}

#[test]
fn face_groups_are_listed_in_primitive_extras() {
    let gltf = export(&shapes::two_part_scene());
    let knob = gltf.meshes().find(|mesh| mesh.name() == Some("knob")).unwrap();
    let extras = knob.primitives().next().unwrap().extras().clone().expect("face extras");
    let value: serde_json::Value = serde_json::from_str(extras.get()).unwrap();
    let labels: Vec<&str> =
        value["cincel"]["faces"].as_array().unwrap().iter().map(|face| face["label"].as_str().unwrap()).collect();
    assert_eq!(labels, ["bottom", "top", "wall"]);
    assert_eq!(value["cincel"]["faces"][2]["firstTriangle"], 64);
}

#[test]
fn generator_names_cincel_and_the_note() {
    let options = GlbOptions { generator_note: Some("test suite".into()), ..Default::default() };
    let bytes = write_glb(&shapes::two_part_scene(), &options).unwrap().bytes;
    let gltf = gltf::Gltf::from_slice(&bytes).unwrap();
    let generator = gltf.document.as_json().asset.generator.clone().unwrap();
    assert_eq!(generator, format!("Cincel {} (test suite)", env!("CARGO_PKG_VERSION")));
}

#[test]
fn malformed_scenes_fail_with_the_offending_part() {
    assert_eq!(
        write_glb(&Scene::default(), &GlbOptions::default()).unwrap_err().to_string(),
        "the scene has no parts to export"
    );

    let mut scene = shapes::two_part_scene();
    scene.parts[1].mesh.positions[5][2] = f64::NAN;
    let message = write_glb(&scene, &GlbOptions::default()).unwrap_err().to_string();
    assert!(message.contains("vertex 5 of part \"knob\"") && message.contains("NaN"), "{message}");

    let mut scene = shapes::two_part_scene();
    scene.parts[0].mesh.triangles[3][1] = 99;
    let message = write_glb(&scene, &GlbOptions::default()).unwrap_err().to_string();
    assert_eq!(message, "triangle 3 of part \"base\" references vertex 99, but the part has 8 vertices");

    let mut scene = shapes::two_part_scene();
    scene.parts[0].material.roughness = 1.5;
    let message = write_glb(&scene, &GlbOptions::default()).unwrap_err().to_string();
    assert_eq!(message, "material roughness of part \"base\" is 1.5, outside the range 0..=1");
}

/// One part of `count` triangles that share no vertices, so it has exactly `3 * count` vertices.
fn disjoint_triangles(count: u32) -> Scene {
    let positions = (0..count)
        .flat_map(|triangle| {
            let x = f64::from(triangle);
            [[x, 0.0, 0.0], [x + 0.5, 0.0, 0.0], [x, 0.0, 1.0]]
        })
        .collect();
    let triangles = (0..count).map(|triangle| [3 * triangle, 3 * triangle + 1, 3 * triangle + 2]).collect();
    let mesh = TriangleMesh { positions, triangles, triangle_faces: Vec::new() };
    let part = Part { name: "strip".into(), mesh, faces: Vec::new(), material: Material::default() };
    Scene { parts: vec![part], ..Scene::default() }
}

fn subtract(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

fn cross(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}

fn dot(a: [f32; 3], b: [f32; 3]) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn length(vector: [f32; 3]) -> f32 {
    dot(vector, vector).sqrt()
}

/// Every corner gets a texture coordinate and a color from its own position, so splits are checkable.
fn painted(scene: &Scene) -> ScenePaint {
    let parts = scene
        .parts
        .iter()
        .map(|part| PartPaint {
            corner_uvs: part
                .mesh
                .triangles
                .iter()
                .enumerate()
                .map(|(t, _)| [[0.25, 0.75], [0.5, 0.5], [(t % 2) as f32, 0.0]])
                .collect(),
            corner_colors: part.mesh.triangles.iter().map(|_| [[1.0, 0.0, 0.0, 1.0]; 3]).collect(),
            texture: Some(0),
        })
        .collect();
    let texture = Texture { width: 2, height: 2, rgba: vec![255; 16], is_pixel_art: true };
    ScenePaint { parts, textures: vec![texture] }
}

#[test]
fn painted_parts_carry_flipped_uvs_linear_colors_and_one_shared_png() {
    let scene = shapes::two_part_scene();
    let options = GlbOptions { paint: Some(painted(&scene)), ..Default::default() };
    let gltf = gltf::Gltf::from_slice(&write_glb(&scene, &options).unwrap().bytes).unwrap();
    let blob = gltf.blob.as_deref().unwrap();
    assert_eq!(gltf.images().count(), 1, "both parts share the one texture");
    let primitive = gltf.meshes().next().unwrap().primitives().next().unwrap();
    let reader = primitive.reader(|_| Some(blob));
    let uvs: Vec<[f32; 2]> = reader.read_tex_coords(0).expect("TEXCOORD_0").into_f32().collect();
    assert!(uvs.contains(&[0.25, 0.25]), "v is flipped for glTF: {uvs:?}");
    let colors: Vec<[f32; 4]> = reader.read_colors(0).expect("COLOR_0").into_rgba_f32().collect();
    assert!(colors.iter().all(|color| *color == [1.0, 0.0, 0.0, 1.0]));
    let material = primitive.material();
    assert!(material.pbr_metallic_roughness().base_color_texture().is_some());
    assert_eq!(material.pbr_metallic_roughness().base_color_factor(), [1.0, 1.0, 1.0, 1.0]);
}

#[test]
fn paint_for_the_wrong_number_of_triangles_is_refused() {
    let scene = shapes::two_part_scene();
    let mut paint = painted(&scene);
    paint.parts[1].corner_uvs.pop();
    let message = write_glb(&scene, &GlbOptions { paint: Some(paint), ..Default::default() }).unwrap_err().to_string();
    assert!(message.contains("knob") && message.contains("corner uvs"), "{message}");
}
