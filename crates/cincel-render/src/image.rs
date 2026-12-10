//! The render result: color, per-pixel part ids and depth, and where each view landed.

use crate::view::View;

/// A tiled render. All buffers are row-major, top row first, `width * height` pixels long.
#[derive(Debug, Clone, PartialEq)]
pub struct RenderedImage {
    pub width: u32,
    pub height: u32,
    /// sRGB color, 8 bits per channel, straight alpha (always opaque).
    pub rgba: Vec<u8>,
    /// Part under each pixel: 0 for background, `i + 1` for `scene.parts[i]`. Decided by majority
    /// of the pixel's samples (ties go to the nearest surface), never altered by overlays.
    pub part_ids: Vec<u16>,
    /// Distance in scene units along the view direction from the plane through the framing center
    /// (larger is farther from the camera); `f32::INFINITY` where `part_ids` is 0.
    pub depth: Vec<f32>,
    /// Outline strength under each pixel (0 none, 1 faint, 2 strong) from the visible surfaces:
    /// silhouettes, part boundaries, depth steps and creases. Lets callers compare a model's lines
    /// with drawn ones without reading them back out of `rgba`.
    pub outlines: Vec<u8>,
    /// One entry per requested view, in request order.
    pub views: Vec<RenderedView>,
}

/// Placement and exact projection of one view tile.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RenderedView {
    pub view: View,
    /// Top-left pixel of the tile in the image.
    pub origin_px: [u32; 2],
    pub size_px: u32,
    pub pixels_per_unit: f64,
    /// Scene point that projects to the tile's geometric center.
    pub center: [f64; 3],
}
