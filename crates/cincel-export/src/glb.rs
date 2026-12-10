//! Binary glTF 2.0 (GLB) export for game engines (Unity glTFast, Godot 4, Roblox): Y up, meters,
//! one named node per part, shaded normals, deduplicated PBR materials, optional levels of detail
//! (MSFT_lod) and, when the scene is painted, texture coordinates, vertex colors and PNG textures.

use crate::ExportError;
use crate::glb_container::frame_glb;
use crate::gltf_document::{DocumentBuilder, PartExtras};
use crate::lod::validate_ratios;
use crate::validation::{validate_colliders, validate_faces_and_material, validate_geometry, validate_paint};
use cincel_scene::{Scene, SceneColliders, ScenePaint};

const GENERATOR_NAME: &str = "Cincel";

/// Settings for [`write_glb`].
#[derive(Debug, Clone, Default, PartialEq)]
pub struct GlbOptions {
    /// Appended to `asset.generator` in parentheses, e.g. the tool or script that produced the model.
    pub generator_note: Option<String>,
    /// Texture coordinates, vertex colors and textures, part for part; `None` exports flat colors.
    pub paint: Option<ScenePaint>,
    /// Lower levels of detail as shares of each part's triangles, e.g. `[0.5, 0.25]`; empty for none.
    pub lod_ratios: Vec<f32>,
    /// Collision shapes part for part, written as OMI_physics_body / OMI_physics_shape.
    pub colliders: Option<SceneColliders>,
    /// Meters per unit of the file's coordinates; `None` writes meters, glTF's own unit. Roblox
    /// reads 1 stud = 0.28 m.
    pub file_unit_meters: Option<f64>,
    /// Most triangles per primitive (Roblox makes one MeshPart per primitive, each up to 20,000).
    pub triangle_limit: Option<usize>,
}

/// A written GLB and what went into it.
#[derive(Debug, Clone, PartialEq)]
pub struct Glb {
    pub bytes: Vec<u8>,
    /// Per part, the triangle count of each level of detail, full mesh first.
    pub level_triangles: Vec<Vec<usize>>,
}

/// Writes `scene` as a GLB file. Fails before writing anything if the scene is malformed.
pub fn write_glb(scene: &Scene, options: &GlbOptions) -> Result<Glb, ExportError> {
    validate_geometry(scene)?;
    scene.parts.iter().try_for_each(validate_faces_and_material)?;
    if let Some(paint) = &options.paint {
        validate_paint(scene, paint)?;
    }
    validate_ratios(&options.lod_ratios)?;
    if let Some(colliders) = &options.colliders {
        validate_colliders(scene, colliders)?;
    }

    let mut builder = DocumentBuilder::new(generator(options));
    let file_unit_meters = options.file_unit_meters.unwrap_or(1.0);
    if !file_unit_meters.is_finite() || file_unit_meters <= 0.0 {
        return Err(ExportError::InvalidFileUnit { meters: file_unit_meters });
    }
    if options.triangle_limit == Some(0) {
        return Err(ExportError::InvalidTriangleLimit);
    }
    // Scene units to file units; every length (vertices, collider sizes) goes through this factor.
    let meters_per_unit = scene.units.meters_per_unit() / file_unit_meters;
    let mut level_triangles = Vec::with_capacity(scene.parts.len());
    for (index, part) in scene.parts.iter().enumerate() {
        let extras = PartExtras {
            paint: options.paint.as_ref().map(|paint| (&paint.parts[index], paint.textures.as_slice())),
            lod_ratios: &options.lod_ratios,
            collider: options.colliders.as_ref().map(|colliders| (&colliders.parts[index], colliders.motion)),
            triangle_limit: options.triangle_limit,
        };
        level_triangles.push(builder.add_part(part, &extras, meters_per_unit)?);
    }
    let document = builder.finish();
    let json = document.root.to_vec().map_err(|error| ExportError::JsonSerialization { message: error.to_string() })?;
    Ok(Glb { bytes: frame_glb(&json, &document.binary)?, level_triangles })
}

fn generator(options: &GlbOptions) -> String {
    let base = format!("{GENERATOR_NAME} {}", crate::CINCEL_VERSION);
    match &options.generator_note {
        Some(note) => format!("{base} ({note})"),
        None => base,
    }
}
