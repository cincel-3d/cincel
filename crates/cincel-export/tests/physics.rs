//! Colliders in the GLB: parts become OMI_physics_body bodies whose child nodes each hold one
//! OMI_physics_shape, sized in meters and turned into glTF axes; bad colliders are refused.

#[path = "../examples/shapes/mod.rs"]
#[allow(dead_code, reason = "shared test shapes; this file uses only some")]
mod shapes;

use cincel_export::{ExportError, GlbOptions, write_glb};
use cincel_scene::{BodyMotion, CollisionShape, PartCollider, SceneColliders};
use serde_json::Value;

const UPRIGHT: [[f64; 3]; 3] = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];

fn document_json(bytes: &[u8]) -> Value {
    let length = u32::from_le_bytes(bytes[12..16].try_into().unwrap()) as usize;
    serde_json::from_slice(&bytes[20..20 + length]).unwrap()
}

fn colliders(motion: BodyMotion, base_shape: CollisionShape) -> SceneColliders {
    let tetrahedron = CollisionShape::Convex {
        positions: vec![[0.0, 0.0, 0.0], [10.0, 0.0, 0.0], [0.0, 10.0, 0.0], [0.0, 0.0, 10.0]],
        triangles: vec![[0, 2, 1], [0, 1, 3], [0, 3, 2], [1, 2, 3]],
    };
    let knob = CollisionShape::Cylinder {
        center: [0.0, 0.0, 30.0],
        axes: UPRIGHT,
        radius_bottom: 8.0,
        radius_top: 8.0,
        height: 20.0,
    };
    SceneColliders {
        motion,
        parts: vec![PartCollider { shapes: vec![base_shape, tetrahedron] }, PartCollider { shapes: vec![knob] }],
    }
}

fn export(colliders: SceneColliders) -> Result<Value, ExportError> {
    let options = GlbOptions { colliders: Some(colliders), ..Default::default() };
    Ok(document_json(&write_glb(&shapes::two_part_scene(), &options)?.bytes))
}

#[test]
fn parts_become_bodies_with_one_child_collider_per_shape() {
    let base = CollisionShape::Box { center: [10.0, 20.0, 5.0], axes: UPRIGHT, size: [40.0, 30.0, 10.0] };
    let document = export(colliders(BodyMotion::Dynamic, base)).unwrap();
    let used: Vec<&str> =
        document["extensionsUsed"].as_array().unwrap().iter().map(|name| name.as_str().unwrap()).collect();
    assert!(used.contains(&"OMI_physics_body") && used.contains(&"OMI_physics_shape"));
    assert!(document.get("extensionsRequired").is_none());

    let shapes = document["extensions"]["OMI_physics_shape"]["shapes"].as_array().unwrap();
    assert_eq!(
        shapes.iter().map(|shape| shape["type"].as_str().unwrap()).collect::<Vec<_>>(),
        ["box", "convex", "cylinder"]
    );
    // Millimeters to meters, and scene Y/Z sizes swap into glTF's Y-up frame.
    assert_eq!(shapes[0]["box"]["size"], serde_json::json!([0.04, 0.01, 0.03]));
    assert_eq!(shapes[2]["cylinder"]["height"].as_f64().unwrap() as f32, 0.02);

    let nodes = document["nodes"].as_array().unwrap();
    let scene_roots: Vec<usize> =
        document["scenes"][0]["nodes"].as_array().unwrap().iter().map(|id| id.as_u64().unwrap() as usize).collect();
    let base_node = &nodes[scene_roots[0]];
    assert_eq!(base_node["extensions"]["OMI_physics_body"]["motion"]["type"], "dynamic");
    assert_eq!(base_node["name"], "base");
    assert!(base_node.get("mesh").is_none(), "Godot drops the mesh of a node it turns into a body");
    let children: Vec<&Value> =
        base_node["children"].as_array().unwrap().iter().map(|id| &nodes[id.as_u64().unwrap() as usize]).collect();
    let (visual, colliders) = children.split_first().unwrap();
    assert_eq!(visual["name"], "base_mesh");
    assert!(visual["mesh"].is_u64() && visual.get("extensions").is_none(), "the mesh child is plain");
    assert_eq!(colliders[0]["extensions"]["OMI_physics_body"]["collider"]["shape"], 0);
    assert_eq!(colliders[0]["translation"], serde_json::json!([0.01, 0.005, -0.02]));
    assert!(colliders.iter().all(|child| child.get("mesh").is_none()), "collider nodes draw nothing");

    let hull_mesh = shapes[1]["convex"]["mesh"].as_u64().unwrap() as usize;
    assert_eq!(document["meshes"][hull_mesh]["name"], "base_collider1");
    let drawn: Vec<u64> = nodes.iter().filter_map(|node| node["mesh"].as_u64()).collect();
    assert!(!drawn.contains(&(hull_mesh as u64)), "the hull mesh is not drawn");
}

#[test]
fn a_static_part_can_collide_with_its_own_triangles() {
    let document = export(colliders(BodyMotion::Static, CollisionShape::PartMesh)).unwrap();
    let shapes = document["extensions"]["OMI_physics_shape"]["shapes"].as_array().unwrap();
    let nodes = document["nodes"].as_array().unwrap();
    let base = nodes.iter().find(|node| node["name"] == "base").unwrap();
    let visual = nodes.iter().find(|node| node["name"] == "base_mesh").unwrap();
    assert_eq!(shapes[0]["trimesh"]["mesh"], visual["mesh"]);
    assert_eq!(base["extensions"]["OMI_physics_body"]["motion"]["type"], "static");
}

#[test]
fn moving_triangle_colliders_and_mismatched_parts_are_refused() {
    let error = export(colliders(BodyMotion::Dynamic, CollisionShape::PartMesh)).unwrap_err();
    assert_eq!(error, ExportError::ConcaveMovingBody { part: "base".into() });
    let mut short = colliders(BodyMotion::Static, CollisionShape::PartMesh);
    short.parts.pop();
    assert_eq!(export(short).unwrap_err(), ExportError::ColliderCountMismatch { expected: 2, found: 1 });
    let flat = CollisionShape::Box { center: [0.0; 3], axes: UPRIGHT, size: [10.0, 0.0, 10.0] };
    assert!(matches!(
        export(colliders(BodyMotion::Static, flat)).unwrap_err(),
        ExportError::InvalidCollisionShape { shape: 0, .. }
    ));
}
