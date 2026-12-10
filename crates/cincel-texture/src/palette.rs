//! Flat colors in one small palette texture: every distinct part color gets a square cell, and
//! every corner of a part points at the middle of its cell. One texture serves the whole model,
//! so an engine draws it with one material and no unwrapped UVs.

use cincel_scene::{PartPaint, Scene, ScenePaint, Texture};

/// Texels per cell side: mipmaps stay pure down to level 3 (8 → 1 texel) before cells blend.
const CELL_TEXELS: usize = 8;

pub fn palette(scene: &Scene) -> ScenePaint {
    let mut colors: Vec<[u8; 4]> = Vec::new();
    let part_cells: Vec<usize> = scene
        .parts
        .iter()
        .map(|part| {
            let [red, green, blue, _] =
                part.material.base_color.map(|channel| (channel.clamp(0.0, 1.0) * 255.0).round() as u8);
            // Opaque texels: the material keeps the part's alpha, so it is not applied twice.
            let color = [red, green, blue, u8::MAX];
            colors.iter().position(|seen| *seen == color).unwrap_or_else(|| {
                colors.push(color);
                colors.len() - 1
            })
        })
        .collect();
    let cells_per_side = (colors.len() as f64).sqrt().ceil().max(1.0) as usize;
    let side = (cells_per_side * CELL_TEXELS).next_power_of_two();
    let mut rgba = vec![0u8; side * side * 4];
    for (cell, color) in colors.iter().enumerate() {
        let (cell_column, cell_row) = (cell % cells_per_side, cell / cells_per_side);
        for row in cell_row * CELL_TEXELS..(cell_row + 1) * CELL_TEXELS {
            for column in cell_column * CELL_TEXELS..(cell_column + 1) * CELL_TEXELS {
                rgba[(row * side + column) * 4..][..4].copy_from_slice(color);
            }
        }
    }
    let parts = scene
        .parts
        .iter()
        .zip(&part_cells)
        .map(|(part, &cell)| {
            let center = [
                ((cell % cells_per_side) as f32 + 0.5) * CELL_TEXELS as f32 / side as f32,
                // Rows run top to bottom in the image; v runs bottom to top.
                1.0 - ((cell / cells_per_side) as f32 + 0.5) * CELL_TEXELS as f32 / side as f32,
            ];
            PartPaint {
                corner_uvs: vec![[center; 3]; part.mesh.triangles.len()],
                corner_colors: Vec::new(),
                texture: Some(0),
            }
        })
        .collect();
    ScenePaint { parts, textures: vec![Texture { width: side, height: side, rgba, is_pixel_art: true }] }
}
