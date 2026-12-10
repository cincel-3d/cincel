//! The reference sheet as the agent sees it: before naming views, each drawing numbered in reading
//! order; after, each view with its A1–H8 grid.

use super::{PICTURE_LONG_SIDE, Picture, label_margin};
use crate::art_regions::ArtRegions;
use crate::mask::PixelBox;
use crate::sheet::{Detection, Sheet};

pub fn detection_picture(width: usize, height: usize, rgba: &[u8], detection: &Detection) -> Result<Picture, String> {
    let (mut picture, factor) = source(width, height, rgba).fitted(PICTURE_LONG_SIDE);
    for (index, region) in detection.regions.iter().enumerate() {
        let scaled = scale_box(region, factor);
        picture.label(&format!("#{}", index + 1), [scaled.left as f64, scaled.top as f64])?;
    }
    Ok(picture)
}

pub fn grid_picture(sheet: &Sheet) -> Result<Picture, String> {
    let margin = label_margin();
    let (fitted, factor) = source(sheet.width, sheet.height, &sheet.rgba).fitted(PICTURE_LONG_SIDE - 2 * margin);
    let mut picture = Picture::blank(fitted.width + 2 * margin, fitted.height + 2 * margin, [255, 255, 255]);
    picture.paste(&fitted, margin, margin);
    for view in &sheet.views {
        let mut area = scale_box(&view.region, factor);
        area.left += margin as usize;
        area.top += margin as usize;
        picture.draw_grid(&view.grid, area, view.grid.cell_px * factor)?;
        draw_regions(&mut picture, &view.regions, area, factor)?;
    }
    Ok(picture)
}

const REGION_EDGE: [u8; 3] = [230, 30, 200];

/// Region borders in magenta and `#n` at each region's center, so the agent can assign regions
/// to parts by number.
fn draw_regions(picture: &mut Picture, regions: &ArtRegions, area: PixelBox, factor: f64) -> Result<(), String> {
    let label_at = |column: usize, row: usize| {
        let source_column = (((column - area.left) as f64 + 0.5) / factor) as usize;
        let source_row = (((row - area.top) as f64 + 0.5) / factor) as usize;
        if source_column >= regions.width || source_row >= regions.height {
            return 0;
        }
        regions.labels[source_row * regions.width + source_column]
    };
    let (right, bottom) =
        (area.left + (regions.width as f64 * factor) as usize, area.top + (regions.height as f64 * factor) as usize);
    for row in area.top..bottom.min(picture.height as usize - 1) {
        for column in area.left..right.min(picture.width as usize - 1) {
            let here = label_at(column, row);
            if here != 0 && (here != label_at(column + 1, row) || here != label_at(column, row + 1)) {
                let index = (row * picture.width as usize + column) * 4;
                picture.rgba[index..index + 3].copy_from_slice(&REGION_EDGE);
            }
        }
    }
    for (index, center) in regions.centers().iter().enumerate() {
        let position = [area.left as f64 + center[0] * factor - 6.0, area.top as f64 + center[1] * factor - 4.0];
        picture.label(&format!("#{}", index + 1), position)?;
    }
    Ok(())
}

fn source(width: usize, height: usize, rgba: &[u8]) -> Picture {
    Picture { width: width as u32, height: height as u32, rgba: rgba.to_vec() }
}

fn scale_box(region: &PixelBox, factor: f64) -> PixelBox {
    let scale = |value: usize| (value as f64 * factor).round() as usize;
    PixelBox {
        left: scale(region.left),
        top: scale(region.top),
        right: scale(region.right),
        bottom: scale(region.bottom),
    }
}
