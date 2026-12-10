//! Checks a scene before export, so malformed input fails with a precise error instead of producing
//! a file that an importer rejects or renders wrong.

use crate::ExportError;
use cincel_scene::{BodyMotion, CollisionShape, Part, Scene, SceneColliders, ScenePaint};

/// Largest magnitude a coordinate may have; both GLB and STL store positions as 32-bit floats.
const LARGEST_STORABLE_COORDINATE: f64 = f32::MAX as f64;

/// Geometry checks shared by every format: parts exist, coordinates are storable, indices are valid.
pub(crate) fn validate_geometry(scene: &Scene) -> Result<(), ExportError> {
    if scene.parts.is_empty() {
        return Err(ExportError::EmptyScene);
    }
    scene.parts.iter().try_for_each(validate_part_geometry)
}

/// Checks the inputs only GLB uses: face-group references (for shading) and material factors.
pub(crate) fn validate_faces_and_material(part: &Part) -> Result<(), ExportError> {
    validate_face_references(part)?;
    validate_material(part)
}

/// Paint must match the scene part for part and triangle for triangle.
pub(crate) fn validate_paint(scene: &Scene, paint: &ScenePaint) -> Result<(), ExportError> {
    let mismatch = |part: &str, what, expected, found| ExportError::PaintLengthMismatch {
        part: part.into(),
        what,
        expected,
        found,
    };
    if paint.parts.len() != scene.parts.len() {
        return Err(mismatch("(scene)", "parts", scene.parts.len(), paint.parts.len()));
    }
    for (index, texture) in paint.textures.iter().enumerate() {
        if texture.rgba.len() != texture.width * texture.height * 4 || texture.width == 0 || texture.height == 0 {
            let (width, height, bytes) = (texture.width, texture.height, texture.rgba.len());
            return Err(ExportError::TextureSizeMismatch { texture: index, width, height, bytes });
        }
    }
    for (part, part_paint) in scene.parts.iter().zip(&paint.parts) {
        let triangles = part.mesh.triangles.len();
        for (what, found) in
            [("corner uvs", part_paint.corner_uvs.len()), ("corner colors", part_paint.corner_colors.len())]
        {
            if found != 0 && found != triangles {
                return Err(mismatch(&part.name, what, triangles, found));
            }
        }
        if let Some(texture) = part_paint.texture.filter(|texture| *texture >= paint.textures.len()) {
            return Err(ExportError::TextureOutOfRange {
                part: part.name.clone(),
                texture,
                texture_count: paint.textures.len(),
            });
        }
    }
    Ok(())
}

fn validate_part_geometry(part: &Part) -> Result<(), ExportError> {
    let mesh = &part.mesh;
    if mesh.triangles.is_empty() {
        return Err(ExportError::EmptyPart { part: part.name.clone() });
    }
    for (vertex, position) in mesh.positions.iter().enumerate() {
        if let Some(&value) = position.iter().find(|value| !is_storable_coordinate(**value)) {
            return Err(ExportError::NonFiniteCoordinate { part: part.name.clone(), vertex, value });
        }
    }
    let vertex_count = mesh.positions.len();
    for (triangle, corners) in mesh.triangles.iter().enumerate() {
        if let Some(&index) = corners.iter().find(|&&index| index as usize >= vertex_count) {
            return Err(ExportError::IndexOutOfRange { part: part.name.clone(), triangle, index, vertex_count });
        }
    }
    Ok(())
}

fn is_storable_coordinate(value: f64) -> bool {
    value.is_finite() && value.abs() <= LARGEST_STORABLE_COORDINATE
}

fn validate_face_references(part: &Part) -> Result<(), ExportError> {
    let mesh = &part.mesh;
    let face_entry_count = mesh.triangle_faces.len();
    if face_entry_count != 0 && face_entry_count != mesh.triangles.len() {
        return Err(ExportError::FaceListLengthMismatch {
            part: part.name.clone(),
            triangle_count: mesh.triangles.len(),
            face_entry_count,
        });
    }
    let face_group_count = part.faces.len();
    for (triangle, &face) in mesh.triangle_faces.iter().enumerate() {
        if face as usize >= face_group_count {
            return Err(ExportError::FaceGroupOutOfRange { part: part.name.clone(), triangle, face, face_group_count });
        }
    }
    Ok(())
}

fn validate_material(part: &Part) -> Result<(), ExportError> {
    let material = &part.material;
    let [red, green, blue, alpha] = material.base_color;
    let factors = [
        ("base color red", red),
        ("base color green", green),
        ("base color blue", blue),
        ("base color alpha", alpha),
        ("metallic", material.metallic),
        ("roughness", material.roughness),
    ];
    match factors.into_iter().find(|(_, value)| !(0.0..=1.0).contains(value)) {
        Some((factor, value)) => Err(ExportError::MaterialFactorOutOfRange { part: part.name.clone(), factor, value }),
        None => Ok(()),
    }
}

/// Colliders must match the scene part for part, hold finite positive sizes, and keep the part's own
/// triangles to static bodies.
pub(crate) fn validate_colliders(scene: &Scene, colliders: &SceneColliders) -> Result<(), ExportError> {
    if colliders.parts.len() != scene.parts.len() {
        return Err(ExportError::ColliderCountMismatch { expected: scene.parts.len(), found: colliders.parts.len() });
    }
    for (part, collider) in scene.parts.iter().zip(&colliders.parts) {
        for (index, shape) in collider.shapes.iter().enumerate() {
            let invalid = |reason| ExportError::InvalidCollisionShape { part: part.name.clone(), shape: index, reason };
            let is_positive = |value: f64| value.is_finite() && value > 0.0;
            match shape {
                CollisionShape::Box { size, .. } if !size.iter().all(|side| is_positive(*side)) => {
                    return Err(invalid("has a non-positive or non-finite size"));
                }
                CollisionShape::Sphere { radius, .. } if !is_positive(*radius) => {
                    return Err(invalid("has a non-positive radius"));
                }
                CollisionShape::Cylinder { height, radius_bottom, radius_top, .. }
                    if !is_positive(*height) || !is_positive(radius_bottom.max(*radius_top)) =>
                {
                    return Err(invalid("has a non-positive height or radius"));
                }
                CollisionShape::Convex { triangles, .. } if triangles.is_empty() => {
                    return Err(invalid("is a hull without triangles"));
                }
                CollisionShape::PartMesh if colliders.motion != BodyMotion::Static => {
                    return Err(ExportError::ConcaveMovingBody { part: part.name.clone() });
                }
                _ => {}
            }
        }
    }
    Ok(())
}
