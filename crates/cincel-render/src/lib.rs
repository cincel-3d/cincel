//! Deterministic CPU renderer for Cincel scenes: orthographic technical previews an AI agent looks
//! at to check its model, plus per-pixel part ids and depth for pixel-exact comparisons.
//!
//! Output is bit-identical for identical input on every platform: the pipeline uses only IEEE
//! basic arithmetic and square roots (no `powf`, trigonometry or platform intrinsics), fixed-point
//! coverage, and a fixed processing order. The optional `parallel` feature renders views on a
//! thread pool without changing a single byte.
//!
//! Layout: 4 views are tiled 2×2 (row-major in the order given); any other count is a single row.
//! Tiles are separated by a [`TILE_GAP_PX`]-pixel gap. [`RenderedImage::views`] records where each
//! tile landed and its exact scale, so pixels map back to scene coordinates.
//!
//! [`annotate`] draws text, labels and lines with the same font and primitives on any RGBA buffer.

pub mod annotate;
mod camera;
mod color;
mod error;
mod framing;
mod image;
mod layout;
mod math;
mod options;
mod outline;
mod overlay;
mod picture;
mod png_encode;
mod prepare;
mod raster;
mod resolve;
mod shading;
mod span;
mod style;
mod tile;
mod validate;
mod view;

pub use error::RenderError;
pub use image::{RenderedImage, RenderedView};
pub use layout::TILE_GAP_PX;
pub use options::{Framing, Overlays, RenderOptions};
pub use picture::{Picture, PictureRequest, picture};
pub use png_encode::encode_png;
pub use view::View;

use cincel_scene::Scene;

/// Renders `scene` from every view in `options` into one tiled image.
pub fn render(scene: &Scene, options: &RenderOptions) -> Result<RenderedImage, RenderError> {
    validate::check(scene, options)?;
    let prepared = prepare::PreparedScene::new(scene, options.highlight_part.as_deref());
    let cameras = framing::cameras(&options.views, &options.framing, options.view_size_px, &prepared)?;
    let mut image = layout::blank_image(&cameras);
    tile::render_tiles(&prepared, &cameras, layout::tile_targets(&mut image), &options.overlays);
    Ok(image)
}
