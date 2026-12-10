//! A loaded reference sheet: the art, its views with their silhouettes, grids and scales, and the
//! reference frame shared with the model (centered on X and Y, bottom of the object at Z = 0).

use crate::art_regions::{ArtRegions, split};
use crate::calibration::{KnownLength, calibrate};
use crate::grid::Grid;
use crate::mask::{Mask, PixelBox};
use crate::plane::image_axes;
use crate::regions::view_regions;
use crate::segment::{Rgba, foreground};
use cincel_render::View;

pub struct ReferenceView {
    pub view: View,
    /// Silhouette box in sheet pixels.
    pub region: PixelBox,
    /// Silhouette cropped to `region`.
    pub mask: Mask,
    pub pixels_per_unit: f64,
    pub grid: Grid,
    /// Painted regions of the drawing, numbered for the agent to assign to parts.
    pub regions: ArtRegions,
}

pub struct Sheet {
    pub width: usize,
    pub height: usize,
    pub rgba: Vec<u8>,
    pub views: Vec<ReferenceView>,
    /// Object size along X, Y, Z in model units; `None` when no view shows the axis.
    pub size: [Option<f64>; 3],
    pub warnings: Vec<String>,
}

/// The drawings found on a sheet, before the agent names them.
pub struct Detection {
    pub mask: Mask,
    pub regions: Vec<PixelBox>,
}

pub fn detect(image: &Rgba) -> Detection {
    let mask = foreground(image);
    let regions = view_regions(&mask);
    Detection { mask, regions }
}

/// `views[i]` names drawing `i` in reading order; `None` skips a drawing that is not a view.
pub fn load(image: &Rgba, views: &[Option<View>], known: KnownLength) -> Result<Sheet, String> {
    let Detection { mask, regions } = detect(image);
    if regions.len() != views.len() {
        return Err(format!(
            "the sheet has {} drawings but {} view names were given; name every drawing in reading order (skip for drawings that are not views)",
            regions.len(),
            views.len()
        ));
    }
    let named: Vec<(View, PixelBox)> =
        views.iter().zip(&regions).filter_map(|(view, region)| view.map(|view| (view, *region))).collect();
    if named.is_empty() {
        return Err("every drawing was skipped; name at least one view".to_string());
    }
    if let Some((view, _)) = named.iter().find(|(view, _)| image_axes(*view).is_none()) {
        return Err(format!("{view:?} cannot be a reference view; use orthographic views"));
    }
    let (view_list, region_list): (Vec<View>, Vec<PixelBox>) = named.iter().copied().unzip();
    let calibration = calibrate(&view_list, &region_list, known)?;
    let views = named
        .iter()
        .zip(&calibration.pixels_per_unit)
        .map(|((view, region), pixels_per_unit)| {
            let silhouette = mask.crop(*region);
            let regions = split(&crop_rgba(image, region), &silhouette);
            ReferenceView {
                view: *view,
                region: *region,
                mask: silhouette,
                pixels_per_unit: *pixels_per_unit,
                grid: Grid::over(region.width(), region.height()),
                regions,
            }
        })
        .collect();
    Ok(Sheet {
        width: image.width,
        height: image.height,
        rgba: image.pixels.to_vec(),
        views,
        size: calibration.size,
        warnings: calibration.warnings,
    })
}

fn crop_rgba(image: &Rgba, area: &PixelBox) -> Vec<u8> {
    (area.top..area.bottom)
        .flat_map(|row| {
            let start = (row * image.width + area.left) * 4;
            image.pixels[start..start + area.width() * 4].iter().copied()
        })
        .collect()
}

impl Sheet {
    /// Model point at the middle of the object: the frame puts its bottom at Z = 0.
    pub fn frame_center(&self) -> [f64; 3] {
        [0.0, 0.0, self.size[2].unwrap_or(0.0) / 2.0]
    }

    pub fn view(&self, view: View) -> Result<&ReferenceView, String> {
        self.views.iter().find(|candidate| candidate.view == view).ok_or_else(|| {
            let available: Vec<String> =
                self.views.iter().map(|view| format!("{:?}", view.view).to_lowercase()).collect();
            format!("the reference has no {} view; it has {}", format!("{view:?}").to_lowercase(), available.join(", "))
        })
    }
}

impl ReferenceView {
    /// Model coordinates of a point given in region pixels, as `[(axis, value); 2]` for the image's
    /// right and up directions.
    pub fn to_model(&self, frame_center: [f64; 3], column: f64, row: f64) -> [(usize, f64); 2] {
        let Some((right, up)) = image_axes(self.view) else { unreachable!("sheets only hold orthographic views") };
        let [center_column, center_row] = [self.region.width() as f64 / 2.0, self.region.height() as f64 / 2.0];
        [
            (right.axis, frame_center[right.axis] + right.sign() * (column - center_column) / self.pixels_per_unit),
            (up.axis, frame_center[up.axis] + up.sign() * (center_row - row) / self.pixels_per_unit),
        ]
    }

    /// Cell side in model units.
    pub fn cell_size(&self) -> f64 {
        self.grid.cell_px / self.pixels_per_unit
    }

    /// The drawing alone as opaque RGBA over `region`, background painted white: what a
    /// segmenter should see, without the colors hidden under removed background.
    pub fn drawing_rgba(&self, sheet: &Sheet) -> Vec<u8> {
        let mut pixels = Vec::with_capacity(self.region.width() * self.region.height() * 4);
        for row in 0..self.region.height() {
            for column in 0..self.region.width() {
                let start = ((self.region.top + row) * sheet.width + self.region.left + column) * 4;
                let color = if self.mask.get(column, row) { &sheet.rgba[start..start + 3] } else { &WHITE };
                pixels.extend_from_slice(color);
                pixels.push(OPAQUE);
            }
        }
        pixels
    }
}

const WHITE: [u8; 3] = [255, 255, 255];
const OPAQUE: u8 = 255;
