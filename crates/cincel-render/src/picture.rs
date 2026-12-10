//! One PNG tiling several views, captioned with each view's scale so sizes can be read off the
//! picture: what an agent (or a person) asks for when it wants to look at the model.

use crate::{RenderOptions, View, encode_png, render};
use cincel_scene::Scene;

/// Tile side when none is asked: 2×2 tiles of 384 px make a 768 px image (~800 tokens).
const DEFAULT_TILE_PX: u32 = 384;
const MIN_TILE_PX: u32 = 128;
const MAX_TILE_PX: u32 = 1024;

#[derive(Debug, Clone, Default)]
pub struct PictureRequest {
    /// Empty means front, right, top and iso.
    pub views: Vec<View>,
    /// Pixels per view tile; the default when `None`.
    pub size: Option<u32>,
    /// Part drawn normally while the rest fades.
    pub highlight: Option<String>,
    pub labels: bool,
}

pub struct Picture {
    pub png: Vec<u8>,
    /// "768x768 px | FRONT -Y 0.130mm/px, ...".
    pub caption: String,
}

pub fn picture(scene: &Scene, request: &PictureRequest) -> Result<Picture, String> {
    let mut options = RenderOptions::default();
    if !request.views.is_empty() {
        options.views = request.views.clone();
    }
    let size = request.size.unwrap_or(DEFAULT_TILE_PX);
    if !(MIN_TILE_PX..=MAX_TILE_PX).contains(&size) {
        return Err(format!("size {size} is out of range; use {MIN_TILE_PX}–{MAX_TILE_PX}"));
    }
    options.view_size_px = size;
    options.highlight_part = request.highlight.clone();
    options.overlays.part_labels = request.labels;
    let image = render(scene, &options).map_err(|error| error.to_string())?;
    let png = encode_png(&image).map_err(|error| error.to_string())?;
    let scales: Vec<String> = image
        .views
        .iter()
        .map(|view| format!("{} {:.3}{}/px", view.view.label(), 1.0 / view.pixels_per_unit, scene.units.symbol()))
        .collect();
    Ok(Picture { png, caption: format!("{}x{} px | {}", image.width, image.height, scales.join(", ")) })
}
