//! Model over art, one tile per view: gray where they agree, red where the model has material the
//! art does not, blue where the art has material the model lacks; inner lines dark gray when both
//! have them, dark blue when only the art does, dark red when only the model does; grid on top.

use super::{PICTURE_LONG_SIDE, Picture, label_margin, side_by_side};
use crate::compare::{ViewComparison, view_name};
use crate::mask::{Mask, PixelBox};
use crate::sheet::Sheet;

const BOTH: [u8; 3] = [185, 185, 185];
const MODEL_ONLY: [u8; 3] = [225, 50, 40];
const ART_ONLY: [u8; 3] = [40, 110, 235];
const NEITHER: [u8; 3] = [255, 255, 255];
const LINE_MATCHED: [u8; 3] = [70, 70, 70];
const LINE_MISSING: [u8; 3] = [10, 40, 150];
const LINE_EXTRA: [u8; 3] = [140, 10, 10];
/// Lines are one canvas pixel wide; drawn this many pixels each side so they survive downscaling.
const LINE_HALF_WIDTH: usize = 1;
const TILE_GAP: u32 = 8;

pub fn comparison_picture(sheet: &Sheet, comparisons: &[ViewComparison]) -> Result<Picture, String> {
    let tiles = comparisons.iter().map(|comparison| tile(sheet, comparison)).collect::<Result<Vec<_>, String>>()?;
    Ok(side_by_side(&tiles, TILE_GAP).fitted(PICTURE_LONG_SIDE).0)
}

fn tile(sheet: &Sheet, comparison: &ViewComparison) -> Result<Picture, String> {
    let canvas = &comparison.canvas;
    let margin = label_margin() as usize;
    let content = match comparison.aligned_model.bounds() {
        Some(model) => model.union(&canvas.region),
        None => canvas.region,
    };
    let crop = PixelBox {
        left: content.left.saturating_sub(margin),
        top: content.top.saturating_sub(2 * margin),
        right: (content.right + margin).min(canvas.side),
        bottom: (content.bottom + margin).min(canvas.side),
    };
    let mut picture = Picture::blank(crop.width() as u32, crop.height() as u32, NEITHER);
    for row in crop.top..crop.bottom {
        for column in crop.left..crop.right {
            let color = match (canvas.reference.get(column, row), comparison.aligned_model.get(column, row)) {
                (true, true) => BOTH,
                (false, true) => MODEL_ONLY,
                (true, false) => ART_ONLY,
                (false, false) => continue,
            };
            let index = ((row - crop.top) * crop.width() + (column - crop.left)) * 4;
            picture.rgba[index..index + 3].copy_from_slice(&color);
        }
    }
    if let Some(lines) = &comparison.lines {
        for (mask, color) in [
            (&lines.matched_lines, LINE_MATCHED),
            (&lines.missing_lines, LINE_MISSING),
            (&lines.extra_lines, LINE_EXTRA),
        ] {
            draw_line_mask(&mut picture, mask, crop, color);
        }
    }
    let region = PixelBox {
        left: canvas.region.left - crop.left,
        top: canvas.region.top - crop.top,
        right: canvas.region.right - crop.left,
        bottom: canvas.region.bottom - crop.top,
    };
    let grid = &sheet.view(canvas.view)?.grid;
    picture.draw_grid(grid, region, canvas.cell_px)?;
    let title = format!("{} {:.2}", view_name(canvas.view).to_uppercase(), comparison.metrics.iou);
    picture.label(&title, [2.0, 2.0])?;
    Ok(picture)
}

/// Paints `mask` (canvas coordinates) into the cropped tile, thickened by `LINE_HALF_WIDTH`.
fn draw_line_mask(picture: &mut Picture, mask: &Mask, crop: PixelBox, color: [u8; 3]) {
    for row in crop.top..crop.bottom {
        for column in crop.left..crop.right {
            if !mask.get(column, row) {
                continue;
            }
            let rows = row.saturating_sub(LINE_HALF_WIDTH).max(crop.top)..(row + LINE_HALF_WIDTH + 1).min(crop.bottom);
            for y in rows {
                let columns = column.saturating_sub(LINE_HALF_WIDTH).max(crop.left)
                    ..(column + LINE_HALF_WIDTH + 1).min(crop.right);
                for x in columns {
                    let index = ((y - crop.top) * crop.width() + (x - crop.left)) * 4;
                    picture.rgba[index..index + 3].copy_from_slice(&color);
                }
            }
        }
    }
}
