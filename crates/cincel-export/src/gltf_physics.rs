//! Colliders as OMI_physics_body and OMI_physics_shape, the glTF physics extensions Godot 4 imports
//! natively. The part's node becomes the body, its mesh drawn by a child node; each shape is another
//! child holding only a collider, so loaders without the extensions see empty nodes and draw nothing
//! extra.

use crate::ExportError;
use crate::binary_buffer::BinaryBuffer;
use crate::gltf_accessors::{push_positions, push_triangle_indices};
use crate::gltf_axes::{scene_direction_to_gltf, scene_point_to_gltf};
use cincel_scene::{BodyMotion, CollisionShape, PartCollider};
use gltf_json as json;
use json::mesh::{Mode, Primitive, Semantic};
use json::validation::Checked::Valid;
use serde_json::{Value, json};
use std::collections::BTreeMap;

pub(crate) const BODY_EXTENSION: &str = "OMI_physics_body";
const SHAPE_EXTENSION: &str = "OMI_physics_shape";

/// Every shape of the document, which OMI keeps in one list at the root.
#[derive(Default)]
pub(crate) struct PhysicsTable {
    shapes: Vec<Value>,
}

/// The part a collider belongs to, as the document already holds it.
pub(crate) struct BodyPart<'a> {
    pub name: &'a str,
    /// The node to become the body; it draws nothing itself.
    pub node: json::Index<json::Node>,
    /// The part's full mesh, for triangle colliders.
    pub mesh: json::Index<json::Mesh>,
}

impl PhysicsTable {
    /// Makes `part` a body moving as `motion`, with one child collider node per shape.
    pub fn add_part(
        &mut self,
        root: &mut json::Root,
        buffer: &mut BinaryBuffer,
        part: &BodyPart,
        collider: &PartCollider,
        motion: BodyMotion,
        meters_per_unit: f64,
    ) -> Result<(), ExportError> {
        let mut children = Vec::with_capacity(collider.shapes.len());
        for (index, shape) in collider.shapes.iter().enumerate() {
            let name = format!("{}_collider{index}", part.name);
            let (description, placement) = describe(root, buffer, shape, part, &name, meters_per_unit);
            self.shapes.push(description);
            let body = json!({ "collider": { "shape": self.shapes.len() - 1 } });
            let mut node = json::Node {
                name: Some(name),
                extensions: Some(extension(BODY_EXTENSION, body)),
                ..Default::default()
            };
            if let Some((translation, rotation)) = placement {
                node.translation = Some(translation);
                node.rotation = Some(json::scene::UnitQuaternion(rotation));
            }
            children.push(root.push(node));
        }
        let motion_type = match motion {
            BodyMotion::Static => "static",
            BodyMotion::Kinematic => "kinematic",
            BodyMotion::Dynamic => "dynamic",
        };
        let body = &mut root.nodes[part.node.value()];
        body.extensions
            .get_or_insert_with(Default::default)
            .others
            .insert(BODY_EXTENSION.into(), json!({ "motion": { "type": motion_type } }));
        body.children.get_or_insert_with(Vec::new).extend(children);
        Ok(())
    }

    /// Declares the shape list and both extensions, if any part has a collider.
    pub fn finish(self, root: &mut json::Root) {
        if self.shapes.is_empty() {
            return;
        }
        let shapes = json!({ "shapes": self.shapes });
        root.extensions.get_or_insert_with(Default::default).others.insert(SHAPE_EXTENSION.into(), shapes);
        root.extensions_used.extend([BODY_EXTENSION.to_owned(), SHAPE_EXTENSION.to_owned()]);
    }
}

fn extension(name: &str, value: Value) -> json::extensions::scene::Node {
    let mut extension = json::extensions::scene::Node::default();
    extension.others.insert(name.to_owned(), value);
    extension
}

type Placement = Option<([f32; 3], [f32; 4])>;

/// The OMI description of `shape` and, for centered shapes, the child node's translation and rotation.
fn describe(
    root: &mut json::Root,
    buffer: &mut BinaryBuffer,
    shape: &CollisionShape,
    part: &BodyPart,
    name: &str,
    meters_per_unit: f64,
) -> (Value, Placement) {
    // Sizes stay f64 so the JSON reads 0.04, not the f32 round-trip 0.03999999910593033.
    let meters = |length: f64| length * meters_per_unit;
    let at =
        |center: [f64; 3], axes: &[[f64; 3]; 3]| Some((scene_point_to_gltf(center, meters_per_unit), quaternion(axes)));
    match shape {
        CollisionShape::Box { center, axes, size } => {
            // Local glTF axes are the scene's X, Z and -Y (see `gltf_frame`), so Y and Z sizes swap.
            let size = [meters(size[0]), meters(size[2]), meters(size[1])];
            (json!({ "type": "box", "box": { "size": size } }), at(*center, axes))
        }
        CollisionShape::Sphere { center, radius } => {
            let placement = Some((scene_point_to_gltf(*center, meters_per_unit), [0.0, 0.0, 0.0, 1.0]));
            (json!({ "type": "sphere", "sphere": { "radius": meters(*radius) } }), placement)
        }
        CollisionShape::Cylinder { center, axes, radius_bottom, radius_top, height } => {
            let cylinder = json!({ "height": meters(*height), "radiusBottom": meters(*radius_bottom), "radiusTop": meters(*radius_top) });
            (json!({ "type": "cylinder", "cylinder": cylinder }), at(*center, axes))
        }
        CollisionShape::Convex { positions, triangles } => {
            let mesh = push_hull_mesh(root, buffer, name, positions, triangles, meters_per_unit);
            (json!({ "type": "convex", "convex": { "mesh": mesh.value() } }), None)
        }
        CollisionShape::PartMesh => (json!({ "type": "trimesh", "trimesh": { "mesh": part.mesh.value() } }), None),
    }
}

/// A mesh only a shape points at: positions and triangles, no material, drawn by no node.
fn push_hull_mesh(
    root: &mut json::Root,
    buffer: &mut BinaryBuffer,
    name: &str,
    positions: &[[f64; 3]],
    triangles: &[[u32; 3]],
    meters_per_unit: f64,
) -> json::Index<json::Mesh> {
    let positions: Vec<[f32; 3]> = positions.iter().map(|point| scene_point_to_gltf(*point, meters_per_unit)).collect();
    let accessor = push_positions(root, buffer, &positions);
    let indices = push_triangle_indices(root, buffer, triangles, positions.len());
    let primitive = Primitive {
        attributes: BTreeMap::from([(Valid(Semantic::Positions), accessor)]),
        extensions: None,
        extras: None,
        indices: Some(indices),
        material: None,
        mode: Valid(Mode::Triangles),
        targets: None,
    };
    root.push(json::Mesh {
        extensions: None,
        extras: None,
        name: Some(name.to_owned()),
        primitives: vec![primitive],
        weights: None,
    })
}

/// The shape's frame as a glTF rotation. OMI runs cylinders along local +Y, so the shape's local
/// axes map to glTF as X ↦ X, Z (the cylinder axis) ↦ Y and -Y ↦ Z: the same proper rotation
/// that turns the scene into glTF, applied on both sides.
fn quaternion(axes: &[[f64; 3]; 3]) -> [f32; 4] {
    let direction = |axis: [f64; 3]| scene_direction_to_gltf(axis.map(|value| value as f32)).map(f64::from);
    let columns = [direction(axes[0]), direction(axes[2]), direction(axes[1]).map(|value| -value)];
    from_columns(columns)
}

/// Unit quaternion (x, y, z, w) of the rotation whose columns are `columns` (Shepperd's method,
/// branching on the largest diagonal term for precision).
fn from_columns(columns: [[f64; 3]; 3]) -> [f32; 4] {
    let at = |row: usize, column: usize| columns[column][row];
    let trace = at(0, 0) + at(1, 1) + at(2, 2);
    let [x, y, z, w] = if trace > 0.0 {
        let scale = (trace + 1.0).sqrt() * 2.0;
        [(at(2, 1) - at(1, 2)) / scale, (at(0, 2) - at(2, 0)) / scale, (at(1, 0) - at(0, 1)) / scale, 0.25 * scale]
    } else if at(0, 0) > at(1, 1) && at(0, 0) > at(2, 2) {
        let scale = (1.0 + at(0, 0) - at(1, 1) - at(2, 2)).sqrt() * 2.0;
        [0.25 * scale, (at(0, 1) + at(1, 0)) / scale, (at(0, 2) + at(2, 0)) / scale, (at(2, 1) - at(1, 2)) / scale]
    } else if at(1, 1) > at(2, 2) {
        let scale = (1.0 + at(1, 1) - at(0, 0) - at(2, 2)).sqrt() * 2.0;
        [(at(0, 1) + at(1, 0)) / scale, 0.25 * scale, (at(1, 2) + at(2, 1)) / scale, (at(0, 2) - at(2, 0)) / scale]
    } else {
        let scale = (1.0 + at(2, 2) - at(0, 0) - at(1, 1)).sqrt() * 2.0;
        [(at(0, 2) + at(2, 0)) / scale, (at(1, 2) + at(2, 1)) / scale, 0.25 * scale, (at(1, 0) - at(0, 1)) / scale]
    };
    [x, y, z, w].map(|value| value as f32)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_upright_scene_cylinder_needs_no_turn_in_gltf() {
        let upright = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];
        assert_eq!(quaternion(&upright), [0.0, 0.0, 0.0, 1.0]);
    }

    #[test]
    fn a_cylinder_lying_along_scene_x_points_gltf_y_at_x() {
        // Local Z (the axis) along scene X; local X along scene Z.
        let lying = [[0.0, 0.0, 1.0], [0.0, -1.0, 0.0], [1.0, 0.0, 0.0]];
        let [x, y, z, w] = quaternion(&lying).map(f64::from);
        // Rotating glTF +Y by this quaternion must give glTF +X.
        let turned_y = [2.0 * (x * y - w * z), 1.0 - 2.0 * (x * x + z * z), 2.0 * (y * z + w * x)];
        assert!(
            (turned_y[0] - 1.0).abs() < 1e-6 && turned_y[1].abs() < 1e-6 && turned_y[2].abs() < 1e-6,
            "{turned_y:?}"
        );
    }
}
