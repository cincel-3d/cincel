//! Images handed to the agent: the reference sheet with its grid, and model-versus-art overlays.
//! One PNG per call, sized so its token cost stays predictable.

pub mod comparison;
pub mod sheet;

use crate::grid::Grid;
use crate::mask::PixelBox;
use cincel_render::annotate::{draw_label, stroke_segment, text_size};
use image::{ImageBuffer, Rgba as Pixel, imageops};

/// Longest side of any picture returned, in pixels.
pub const PICTURE_LONG_SIDE: u32 = 1024;
const GRID_COLOR: [u8; 3] = [40, 120, 220];
const GRID_OPACITY: f32 = 0.55;
const GRID_LINE_WIDTH: f64 = 1.0;
const TEXT_SCALE: u32 = 1;
/// Pixels between a grid and its column letters or row numbers.
const LABEL_GAP: f64 = 3.0;

pub struct Picture {
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
}

impl Picture {
    pub fn blank(width: u32, height: u32, color: [u8; 3]) -> Picture {
        let rgba = (0..width as usize * height as usize).flat_map(|_| [color[0], color[1], color[2], 255]).collect();
        Picture { width, height, rgba }
    }

    /// Scaled copy whose long side is at most `long_side` (never enlarged), and the factor used.
    pub fn fitted(&self, long_side: u32) -> (Picture, f64) {
        let factor = (f64::from(long_side) / f64::from(self.width.max(self.height))).min(1.0);
        if factor >= 1.0 {
            return (Picture { width: self.width, height: self.height, rgba: self.rgba.clone() }, 1.0);
        }
        let (width, height) = (
            ((f64::from(self.width) * factor).round() as u32).max(1),
            ((f64::from(self.height) * factor).round() as u32).max(1),
        );
        let source: ImageBuffer<Pixel<u8>, &[u8]> =
            ImageBuffer::from_raw(self.width, self.height, self.rgba.as_slice())
                .expect("buffer size matches width × height");
        let scaled = imageops::resize(&source, width, height, imageops::FilterType::Triangle);
        (Picture { width, height, rgba: scaled.into_raw() }, factor)
    }

    pub fn paste(&mut self, other: &Picture, left: u32, top: u32) {
        for row in 0..other.height.min(self.height.saturating_sub(top)) {
            let source = (row * other.width) as usize * 4;
            let target = ((top + row) * self.width + left) as usize * 4;
            let length = other.width.min(self.width - left) as usize * 4;
            self.rgba[target..target + length].copy_from_slice(&other.rgba[source..source + length]);
        }
    }

    pub fn encode_png(&self) -> Result<Vec<u8>, String> {
        let mut bytes = Vec::new();
        let encoder = image::codecs::png::PngEncoder::new(&mut bytes);
        image::ImageEncoder::write_image(encoder, &self.rgba, self.width, self.height, image::ExtendedColorType::Rgba8)
            .map_err(|error| format!("could not encode the picture as PNG: {error}"))?;
        Ok(bytes)
    }

    /// Grid lines over `area` (picture pixels, cells of `cell_px`) with letters above and numbers
    /// to the left, the same names the reports use.
    pub fn draw_grid(&mut self, grid: &Grid, area: PixelBox, cell_px: f64) -> Result<(), String> {
        let (left, top) = (area.left as f64, area.top as f64);
        let (right, bottom) = (left + grid.columns as f64 * cell_px, top + grid.rows as f64 * cell_px);
        for column in 0..=grid.columns {
            let x = left + column as f64 * cell_px;
            self.line([x, top], [x, bottom])?;
        }
        for row in 0..=grid.rows {
            let y = top + row as f64 * cell_px;
            self.line([left, y], [right, y])?;
        }
        for column in 0..grid.columns {
            let text = Grid::column_name(column).to_string();
            let [width, height] = text_size(&text, TEXT_SCALE);
            let x = left + (column as f64 + 0.5) * cell_px - f64::from(width) / 2.0;
            self.label(&text, [x, top - LABEL_GAP - f64::from(height)])?;
        }
        for row in 0..grid.rows {
            let text = (row + 1).to_string();
            let [width, height] = text_size(&text, TEXT_SCALE);
            let y = top + (row as f64 + 0.5) * cell_px - f64::from(height) / 2.0;
            self.label(&text, [left - LABEL_GAP - f64::from(width), y])?;
        }
        Ok(())
    }

    pub fn label(&mut self, text: &str, top_left: [f64; 2]) -> Result<(), String> {
        let position = [top_left[0].round() as i64, top_left[1].round() as i64];
        draw_label(&mut self.rgba, self.width, self.height, text, position, TEXT_SCALE)
            .map_err(|error| error.to_string())
    }

    fn line(&mut self, from: [f64; 2], to: [f64; 2]) -> Result<(), String> {
        stroke_segment(&mut self.rgba, self.width, self.height, from, to, GRID_LINE_WIDTH, GRID_COLOR, GRID_OPACITY)
            .map_err(|error| error.to_string())
    }
}

/// Room to leave around a grid for its letters and numbers.
pub fn label_margin() -> u32 {
    let [width, height] = text_size("88", TEXT_SCALE);
    width.max(height) + 2 * (LABEL_GAP as u32 + 2 * cincel_render::annotate::LABEL_PADDING_FONT_PIXELS)
}

/// Pictures side by side on white, `gap` pixels apart.
pub fn side_by_side(pictures: &[Picture], gap: u32) -> Picture {
    let width =
        pictures.iter().map(|picture| picture.width).sum::<u32>() + gap * pictures.len().saturating_sub(1) as u32;
    let height = pictures.iter().map(|picture| picture.height).max().unwrap_or(1);
    let mut joined = Picture::blank(width.max(1), height, [255, 255, 255]);
    let mut left = 0;
    for picture in pictures {
        joined.paste(picture, left, 0);
        left += picture.width + gap;
    }
    joined
}
