//! Annotations drawn over a finished tile: view label, scale bar, axis triad and part labels.
//! They touch only the tile's colors, never its part ids or depth.

pub(crate) mod canvas;
mod font;
mod labels;
mod scale_bar;
pub(crate) mod text;
mod triad;

use crate::camera::Camera;
use crate::options::Overlays;
use crate::prepare::PreparedScene;
use canvas::Canvas;

/// One font pixel grows by one screen pixel per this many pixels of tile size, so labels stay
/// legible when an agent's image pipeline downsizes a large render.
const TILE_PIXELS_PER_TEXT_SCALE: usize = 192;
const MAXIMUM_TEXT_SCALE: usize = 4;
/// Distance of corner overlays from the tile edge, in font pixels.
const INSET_FONT_PIXELS: i64 = 4;

/// `rgba_rows` are the tile's pixel rows, 4 bytes per pixel.
pub(crate) fn draw(rgba_rows: &mut [&mut [u8]], camera: &Camera, scene: &PreparedScene, overlays: &Overlays) {
    let size_px = rgba_rows.len();
    let scale = (size_px / TILE_PIXELS_PER_TEXT_SCALE).clamp(1, MAXIMUM_TEXT_SCALE) as i64;
    let inset = INSET_FONT_PIXELS * scale;
    let mut canvas = Canvas::new(rgba_rows);
    if overlays.part_labels {
        labels::draw_part_labels(&mut canvas, camera, scene, scale);
    }
    if overlays.view_label {
        labels::draw_view_label(&mut canvas, camera.view, scale, inset);
    }
    // A screen-space bar would mislead on the isometric view, where every axis is foreshortened.
    if overlays.scale_bar && camera.view.is_axis_aligned() {
        scale_bar::draw(&mut canvas, camera.pixels_per_unit, scene.units, scale, inset);
    }
    if overlays.axes {
        triad::draw(&mut canvas, camera, scale, inset);
    }
}
