//! The shared working canvas of one comparison: the art's silhouette and the model's render at the
//! same scale, with the art centered, plus the mapping from canvas pixels back to grid cells.

use crate::grid::Grid;
use crate::mask::{Mask, PixelBox};
use crate::sheet::{ReferenceView, Sheet};
use cincel_render::{Framing, Overlays, RenderOptions, View, render};
use cincel_scene::Scene;

/// Longest side of the art's silhouette while comparing: enough for sub-millimetre detail on a
/// prop, small enough that a comparison stays in milliseconds.
const WORKING_LONG_SIDE: f64 = 512.0;
/// Room around the art for model parts that stick out, as a fraction of the art's long side.
const CANVAS_MARGIN_FRACTION: f64 = 0.25;
/// Outline strength the renderer gives real edges (faint lines only appear when highlighting).
const STRONG_OUTLINE: u8 = 2;

pub struct WorkingCanvas {
    pub view: View,
    pub side: usize,
    pub reference: Mask,
    pub model: Mask,
    /// Part index + 1 under each canvas pixel (0 = none), before any alignment shift.
    pub part_ids: Vec<u16>,
    /// Strong model outlines (silhouette, part borders, steps, creases) per canvas pixel, unshifted.
    pub model_lines: Mask,
    pub pixels_per_unit: f64,
    /// Where the art's region starts in the canvas, and its size there.
    pub region: PixelBox,
    /// Canvas pixels per grid cell.
    pub cell_px: f64,
}

pub fn build(sheet: &Sheet, reference_view: &ReferenceView, scene: &Scene) -> Result<WorkingCanvas, String> {
    let long_side = reference_view.mask.width.max(reference_view.mask.height) as f64;
    let factor = (WORKING_LONG_SIDE / long_side).min(1.0);
    let art = reference_view.mask.resample(factor);
    let pixels_per_unit = reference_view.pixels_per_unit * factor;
    let model_half = model_half_extent(scene, reference_view.view, sheet.frame_center()) * pixels_per_unit;
    let art_half = art.width.max(art.height) as f64 / 2.0;
    let side = (2.0 * art_half.max(model_half) + 2.0 * CANVAS_MARGIN_FRACTION * long_side * factor).ceil() as usize;
    let side = side.min(4 * WORKING_LONG_SIDE as usize);
    let offset = [(side - art.width) as i64 / 2, (side - art.height) as i64 / 2];
    let mut reference = Mask::new(side, side);
    reference.paste(&art, offset);
    // The art is pasted at an integer offset; the model's frame center goes to the same spot.
    let art_center = [offset[0] as f64 + art.width as f64 / 2.0, offset[1] as f64 + art.height as f64 / 2.0];
    let (part_ids, outlines) =
        render_ids(scene, reference_view.view, sheet.frame_center(), pixels_per_unit, side, art_center)?;
    let model_lines = Mask::from_fn(side, side, |column, row| outlines[row * side + column] >= STRONG_OUTLINE);
    let model = Mask::from_fn(side, side, |column, row| part_ids[row * side + column] != 0);
    Ok(WorkingCanvas {
        view: reference_view.view,
        side,
        reference,
        model,
        part_ids,
        model_lines,
        pixels_per_unit,
        region: PixelBox {
            left: offset[0] as usize,
            top: offset[1] as usize,
            right: offset[0] as usize + art.width,
            bottom: offset[1] as usize + art.height,
        },
        cell_px: reference_view.grid.cell_px * factor,
    })
}

/// Renders part ids with the frame center landing on `art_center` (canvas pixels).
fn render_ids(
    scene: &Scene,
    view: View,
    frame_center: [f64; 3],
    pixels_per_unit: f64,
    side: usize,
    art_center: [f64; 2],
) -> Result<(Vec<u16>, Vec<u8>), String> {
    let Some((right, up)) = crate::plane::image_axes(view) else { unreachable!("sheets only hold orthographic views") };
    // Calibrated framing puts its center at side/2; move it so the frame center lands on the art's center.
    let mut center = frame_center;
    center[right.axis] -= right.sign() * (art_center[0] - side as f64 / 2.0) / pixels_per_unit;
    center[up.axis] += up.sign() * (art_center[1] - side as f64 / 2.0) / pixels_per_unit;
    let options = RenderOptions {
        views: vec![view],
        view_size_px: u32::try_from(side).map_err(|_| format!("comparison canvas of {side} px is too large"))?,
        framing: Framing::Calibrated { pixels_per_unit, center },
        overlays: Overlays { axes: false, scale_bar: false, view_label: false, part_labels: false },
        highlight_part: None,
    };
    let image =
        render(scene, &options).map_err(|error| format!("could not render the model for comparison: {error}"))?;
    Ok((image.part_ids, image.outlines))
}

/// Largest distance from the frame center to the model's bounds within the view's plane.
fn model_half_extent(scene: &Scene, view: View, frame_center: [f64; 3]) -> f64 {
    let Some((low, high)) = scene.bounds() else { return 0.0 };
    let Some((right, up)) = crate::plane::image_axes(view) else { return 0.0 };
    [right.axis, up.axis]
        .iter()
        .map(|&axis| (high[axis] - frame_center[axis]).abs().max((low[axis] - frame_center[axis]).abs()))
        .fold(0.0, f64::max)
}

impl WorkingCanvas {
    /// Name of the grid cell under a canvas pixel. Pixels beyond the art's grid are named after the
    /// nearest edge cell ("above G1"), so errors outside the drawing still point somewhere useful.
    pub fn cell_name(&self, column: usize, row: usize, grid_columns: usize, grid_rows: usize) -> String {
        let cell = |pixel: usize, start: usize| ((pixel as f64 - start as f64) / self.cell_px).floor() as i64;
        let (cell_column, cell_row) = (cell(column, self.region.left), cell(row, self.region.top));
        let clamp = |value: i64, count: usize| value.clamp(0, count as i64 - 1) as usize;
        let name = Grid::cell_name(clamp(cell_column, grid_columns), clamp(cell_row, grid_rows));
        let side = if cell_row < 0 {
            "above "
        } else if cell_row >= grid_rows as i64 {
            "below "
        } else if cell_column < 0 {
            "left of "
        } else if cell_column >= grid_columns as i64 {
            "right of "
        } else {
            ""
        };
        format!("{side}{name}")
    }
}
