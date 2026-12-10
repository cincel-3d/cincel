//! Drawing primitives on sRGB pixel rows: blended rectangles and antialiased strokes and discs.
//! Everything is clipped to the canvas, so overlays can be placed without bounds bookkeeping.

use crate::style::Srgb;

/// Axis-aligned pixel rectangle; may extend past the canvas.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct PixelRect {
    pub x: i64,
    pub y: i64,
    pub width: i64,
    pub height: i64,
}

const BYTES_PER_PIXEL: usize = 4;

/// An image given as its pixel rows of equal length, 4 bytes (RGBA) per pixel.
pub(crate) struct Canvas<'a, 'rows> {
    width: i64,
    height: i64,
    rows: &'a mut [&'rows mut [u8]],
}

impl<'a, 'rows> Canvas<'a, 'rows> {
    pub fn new(rows: &'a mut [&'rows mut [u8]]) -> Self {
        let width = rows.first().map_or(0, |row| row.len() / BYTES_PER_PIXEL);
        Self { width: width as i64, height: rows.len() as i64, rows }
    }

    pub fn width(&self) -> i64 {
        self.width
    }

    pub fn height(&self) -> i64 {
        self.height
    }

    /// Mixes `color` into one pixel; alpha is left as it is.
    pub fn blend(&mut self, x: i64, y: i64, color: Srgb, opacity: f32) {
        if x < 0 || y < 0 || x >= self.width || y >= self.height || opacity <= 0.0 {
            return;
        }
        let opacity = opacity.min(1.0);
        let start = x as usize * BYTES_PER_PIXEL;
        for (target, source) in self.rows[y as usize][start..start + 3].iter_mut().zip(color) {
            let mixed = f32::from(source) * opacity + f32::from(*target) * (1.0 - opacity);
            *target = (mixed + 0.5) as u8;
        }
    }

    pub fn fill_rect(&mut self, rect: PixelRect, color: Srgb, opacity: f32) {
        let visible = self.clip(rect);
        for y in visible.y..visible.y + visible.height {
            for x in visible.x..visible.x + visible.width {
                self.blend(x, y, color, opacity);
            }
        }
    }

    /// Round-capped segment `width` pixels thick between two points in pixel coordinates.
    pub fn stroke_segment(&mut self, from: [f64; 2], to: [f64; 2], width: f64, color: Srgb, opacity: f32) {
        let half_width = width * 0.5;
        self.paint_coverage(bounding_box(&[from, to], half_width), color, opacity, |point| {
            half_width - distance_to_segment(point, from, to)
        });
    }

    pub fn stroke_circle(&mut self, center: [f64; 2], radius: f64, width: f64, color: Srgb) {
        let half_width = width * 0.5;
        self.paint_coverage(bounding_box(&[center], radius + half_width), color, 1.0, |point| {
            half_width - (distance(point, center) - radius).abs()
        });
    }

    pub fn fill_circle(&mut self, center: [f64; 2], radius: f64, color: Srgb) {
        self.paint_coverage(bounding_box(&[center], radius), color, 1.0, |point| radius - distance(point, center));
    }

    /// Paints each pixel by how far its center lies inside the shape (`inside_distance`, in
    /// pixels): a one-pixel ramp gives antialiased edges.
    fn paint_coverage(
        &mut self,
        rect: PixelRect,
        color: Srgb,
        opacity: f32,
        inside_distance: impl Fn([f64; 2]) -> f64,
    ) {
        let visible = self.clip(rect);
        for y in visible.y..visible.y + visible.height {
            for x in visible.x..visible.x + visible.width {
                let center = [x as f64 + 0.5, y as f64 + 0.5];
                let coverage = (inside_distance(center) + 0.5).clamp(0.0, 1.0);
                self.blend(x, y, color, coverage as f32 * opacity);
            }
        }
    }

    /// The part of `rect` on the canvas (empty when none), so loops never walk off-canvas pixels.
    fn clip(&self, rect: PixelRect) -> PixelRect {
        let (left, top) = (rect.x.max(0), rect.y.max(0));
        let right = rect.x.saturating_add(rect.width).min(self.width);
        let bottom = rect.y.saturating_add(rect.height).min(self.height);
        PixelRect { x: left, y: top, width: (right - left).max(0), height: (bottom - top).max(0) }
    }
}

/// Pixels that can be touched by shapes reaching `reach` pixels around `points`.
fn bounding_box(points: &[[f64; 2]], reach: f64) -> PixelRect {
    let extreme =
        |axis: usize, pick: fn(f64, f64) -> f64, start: f64| points.iter().map(|point| point[axis]).fold(start, pick);
    let left = (extreme(0, f64::min, f64::INFINITY) - reach - 1.0).floor() as i64;
    let top = (extreme(1, f64::min, f64::INFINITY) - reach - 1.0).floor() as i64;
    let right = (extreme(0, f64::max, f64::NEG_INFINITY) + reach + 1.0).ceil() as i64;
    let bottom = (extreme(1, f64::max, f64::NEG_INFINITY) + reach + 1.0).ceil() as i64;
    PixelRect { x: left, y: top, width: right - left, height: bottom - top }
}

fn distance(a: [f64; 2], b: [f64; 2]) -> f64 {
    let (delta_x, delta_y) = (a[0] - b[0], a[1] - b[1]);
    (delta_x * delta_x + delta_y * delta_y).sqrt()
}

fn distance_to_segment(point: [f64; 2], from: [f64; 2], to: [f64; 2]) -> f64 {
    let direction = [to[0] - from[0], to[1] - from[1]];
    let length_squared = direction[0] * direction[0] + direction[1] * direction[1];
    if length_squared == 0.0 {
        return distance(point, from);
    }
    let along = ((point[0] - from[0]) * direction[0] + (point[1] - from[1]) * direction[1]) / length_squared;
    let clamped = along.clamp(0.0, 1.0);
    distance(point, [from[0] + direction[0] * clamped, from[1] + direction[1] * clamped])
}
