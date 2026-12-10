//! Scene materials as glTF metallic-roughness materials, one per distinct material and paint, so
//! parts that share a look also share one material in the engine. A painted part takes its colors
//! from its texture or vertex colors, so its base color factor is white (keeping its alpha).

use crate::color::linear_base_color;
use cincel_scene::Material;
use gltf_json as json;
use json::material::{AlphaMode, EmissiveFactor, PbrBaseColorFactor, PbrMetallicRoughness, StrengthFactor};
use json::texture::Info;
use json::validation::Checked::Valid;

/// Alpha at or above this is fully opaque; anything lower needs blending to show through.
const OPAQUE_ALPHA: f32 = 1.0;
const NO_EMISSION: [f32; 3] = [0.0; 3];

/// Deduplicates materials while the document is built: equal scene materials map to one glTF index.
/// Where a part's color comes from besides its material.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub(crate) struct Paint {
    pub texture: Option<json::Index<json::Texture>>,
    pub has_vertex_colors: bool,
}

#[derive(Debug, Default)]
pub(crate) struct MaterialTable {
    written: Vec<(Material, Paint, json::Index<json::Material>)>,
}

impl MaterialTable {
    /// Returns the glTF material for `material` with `paint`, adding it the first time it is seen.
    pub fn index_for(
        &mut self,
        root: &mut json::Root,
        material: &Material,
        paint: Paint,
    ) -> json::Index<json::Material> {
        if let Some((_, _, index)) =
            self.written.iter().find(|(seen, seen_paint, _)| seen == material && *seen_paint == paint)
        {
            return *index;
        }
        let name = format!("material_{}", self.written.len());
        let index = root.push(gltf_material(material, paint, name));
        self.written.push((*material, paint, index));
        index
    }
}

fn gltf_material(material: &Material, paint: Paint, name: String) -> json::Material {
    let is_translucent = material.base_color[3] < OPAQUE_ALPHA;
    let is_painted = paint.texture.is_some() || paint.has_vertex_colors;
    let base_color = if is_painted { [1.0, 1.0, 1.0, material.base_color[3]] } else { material.base_color };
    let base_color_texture = paint.texture.map(|index| Info { index, tex_coord: 0, extensions: None, extras: None });
    json::Material {
        alpha_mode: Valid(if is_translucent { AlphaMode::Blend } else { AlphaMode::Opaque }),
        // Cincel solids are closed with outward winding, so back faces are never visible.
        double_sided: false,
        name: Some(name),
        pbr_metallic_roughness: PbrMetallicRoughness {
            base_color_factor: PbrBaseColorFactor(linear_base_color(base_color)),
            base_color_texture,
            metallic_factor: StrengthFactor(material.metallic),
            roughness_factor: StrengthFactor(material.roughness),
            ..Default::default()
        },
        emissive_factor: EmissiveFactor(NO_EMISSION),
        ..Default::default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn equal_materials_share_one_index() {
        let mut root = json::Root::default();
        let mut table = MaterialTable::default();
        let red = Material { base_color: [1.0, 0.0, 0.0, 1.0], ..Material::default() };
        let first = table.index_for(&mut root, &red, Paint::default());
        let other = table.index_for(&mut root, &Material::default(), Paint::default());
        assert_eq!(table.index_for(&mut root, &red, Paint::default()), first);
        assert_ne!(other, first);
        assert_eq!(root.materials.len(), 2);
    }

    #[test]
    fn translucent_material_blends() {
        let glass = Material { base_color: [0.5, 0.5, 0.5, 0.25], ..Material::default() };
        assert_eq!(gltf_material(&glass, Paint::default(), String::new()).alpha_mode, Valid(AlphaMode::Blend));
    }
}
