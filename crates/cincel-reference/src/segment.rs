//! Separates the drawn object from its background. Transparent images use their alpha; others are
//! flood-filled from the border over colors close to the background. Enclosed regions with the exact
//! background color (a handle's loop, a window) are treated as see-through holes.

use crate::components::without_specks;
use crate::mask::Mask;

/// Alpha below this is background.
const ALPHA_THRESHOLD: u8 = 128;
/// Color distance (0–441 in RGB) still counted as background around the border, for soft shading
/// and JPEG noise.
const BORDER_TOLERANCE: f64 = 40.0;
/// Enclosed regions must match the background more tightly, so light areas of the object survive.
const HOLE_TOLERANCE: f64 = 12.0;
/// Color keying works when at least this share of the border is close to its typical color; below
/// it the background is a photo, texture or gradient, and keying may keep some of it.
const PLAIN_BORDER_SHARE: f64 = 0.9;
/// Specks smaller than this fraction of the image are noise, not parts.
const SPECK_FRACTION: f64 = 0.0002;

pub struct Rgba<'a> {
    pub width: usize,
    pub height: usize,
    pub pixels: &'a [u8],
}

impl Rgba<'_> {
    fn color(&self, column: usize, row: usize) -> [u8; 4] {
        let start = (row * self.width + column) * 4;
        [self.pixels[start], self.pixels[start + 1], self.pixels[start + 2], self.pixels[start + 3]]
    }
}

pub fn foreground(image: &Rgba) -> Mask {
    let has_transparency = has_transparency(image);
    let raw = if has_transparency {
        Mask::from_fn(image.width, image.height, |column, row| image.color(column, row)[3] >= ALPHA_THRESHOLD)
    } else {
        by_background_color(image)
    };
    let min_pixels = ((image.width * image.height) as f64 * SPECK_FRACTION).ceil() as usize;
    without_specks(&raw, min_pixels.max(1))
}

fn has_transparency(image: &Rgba) -> bool {
    image.pixels.as_chunks::<4>().0.iter().any(|pixel| pixel[3] < ALPHA_THRESHOLD)
}

/// True when `foreground` can separate the object without help: the image has transparency or a
/// near-uniform border to flood-fill from.
pub fn background_is_easy(image: &Rgba) -> bool {
    if has_transparency(image) {
        return true;
    }
    let background = border_color(image);
    let border: Vec<(usize, usize)> = border_pixels(image.width, image.height).collect();
    let close =
        border.iter().filter(|(c, r)| color_distance(image.color(*c, *r), background) <= BORDER_TOLERANCE).count();
    close as f64 >= border.len() as f64 * PLAIN_BORDER_SHARE
}

fn by_background_color(image: &Rgba) -> Mask {
    let background = border_color(image);
    let distance = |column: usize, row: usize| color_distance(image.color(column, row), background);
    let mut is_background = Mask::new(image.width, image.height);
    let mut stack: Vec<(usize, usize)> = border_pixels(image.width, image.height).collect();
    while let Some((column, row)) = stack.pop() {
        if is_background.get(column, row) || distance(column, row) > BORDER_TOLERANCE {
            continue;
        }
        is_background.set(column, row, true);
        let (c, r) = (column as i64, row as i64);
        for (x, y) in [(c - 1, r), (c + 1, r), (c, r - 1), (c, r + 1)] {
            if x >= 0 && y >= 0 && (x as usize) < image.width && (y as usize) < image.height {
                stack.push((x as usize, y as usize));
            }
        }
    }
    Mask::from_fn(image.width, image.height, |column, row| {
        !is_background.get(column, row) && distance(column, row) > HOLE_TOLERANCE
    })
}

/// Median of the border pixels per channel: robust to an object touching the edge.
fn border_color(image: &Rgba) -> [u8; 4] {
    let colors: Vec<[u8; 4]> = border_pixels(image.width, image.height).map(|(c, r)| image.color(c, r)).collect();
    std::array::from_fn(|channel| {
        let mut values: Vec<u8> = colors.iter().map(|color| color[channel]).collect();
        values.sort_unstable();
        values[values.len() / 2]
    })
}

fn border_pixels(width: usize, height: usize) -> impl Iterator<Item = (usize, usize)> {
    let horizontal = (0..width).flat_map(move |column| [(column, 0), (column, height - 1)]);
    let vertical = (0..height).flat_map(move |row| [(0, row), (width - 1, row)]);
    horizontal.chain(vertical)
}

fn color_distance(first: [u8; 4], second: [u8; 4]) -> f64 {
    (0..3).map(|channel| (f64::from(first[channel]) - f64::from(second[channel])).powi(2)).sum::<f64>().sqrt()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn image_with(width: usize, height: usize, paint: impl Fn(usize, usize) -> [u8; 4]) -> Vec<u8> {
        (0..height).flat_map(|row| (0..width).map(move |column| (column, row))).flat_map(|(c, r)| paint(c, r)).collect()
    }

    #[test]
    fn ring_on_white_keeps_its_hole() {
        let pixels = image_with(40, 40, |c, r| {
            let distance = ((c as f64 - 20.0).powi(2) + (r as f64 - 20.0).powi(2)).sqrt();
            if (8.0..15.0).contains(&distance) { [200, 60, 40, 255] } else { [255, 255, 255, 255] }
        });
        let mask = foreground(&Rgba { width: 40, height: 40, pixels: &pixels });
        assert!(mask.get(20 + 11, 20), "ring kept");
        assert!(!mask.get(20, 20), "hole stays empty");
    }

    #[test]
    fn light_parts_inside_the_object_survive() {
        let pixels = image_with(30, 30, |c, r| match (c, r) {
            (5..25, 5..25) if (12..18).contains(&c) && (12..18).contains(&r) => [235, 235, 235, 255],
            (5..25, 5..25) => [50, 50, 50, 255],
            _ => [255, 255, 255, 255],
        });
        let mask = foreground(&Rgba { width: 30, height: 30, pixels: &pixels });
        assert!(mask.get(15, 15));
    }

    #[test]
    fn plain_paper_is_easy_and_a_busy_backdrop_is_not() {
        let plain = image_with(30, 30, |c, r| {
            if (10..20).contains(&c) && (5..25).contains(&r) { [40, 40, 40, 255] } else { [240, 236, 228, 255] }
        });
        assert!(background_is_easy(&Rgba { width: 30, height: 30, pixels: &plain }));
        let stripes = image_with(30, 30, |c, r| if (c + r) % 6 < 3 { [30, 90, 40, 255] } else { [200, 180, 120, 255] });
        assert!(!background_is_easy(&Rgba { width: 30, height: 30, pixels: &stripes }));
    }
}
