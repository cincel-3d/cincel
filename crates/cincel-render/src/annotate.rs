//! Drawing on plain RGBA buffers of any size (not only rendered previews) with the renderer's own
//! bitmap font and antialiased primitives, so grid labels and marks on reference images match the
//! previews exactly. Like the renderer, the output is bit-identical on every platform.
//!
//! Buffers are row-major RGBA, 4 bytes per pixel, `width * height * 4` bytes; drawing blends into
//! the color channels and leaves alpha untouched. Shapes may extend past the buffer: they are
//! clipped.

use crate::error::RenderError;
use crate::overlay::canvas::{Canvas, PixelRect};
use crate::overlay::text;

/// Largest text scale accepted (one font pixel drawn as `scale` × `scale` pixels).
pub const MAXIMUM_TEXT_SCALE: u32 = 64;
/// Margin of a label's backdrop around its text on every side, in font pixels (multiply by the
/// scale for pixels).
pub const LABEL_PADDING_FONT_PIXELS: u32 = text::LABEL_PADDING as u32;

/// `[width, height]` in pixels of `text` drawn at `scale`. Height covers capitals, plus the
/// descender rows only when the text has letters that descend.
pub fn text_size(text: &str, scale: u32) -> [u32; 2] {
    text::text_size(text, i64::from(scale)).map(|extent| u32::try_from(extent).unwrap_or(u32::MAX))
}

/// Draws `text` with its top-left corner at `top_left` (pixels, may be off the buffer).
pub fn draw_text(
    rgba: &mut [u8],
    width: u32,
    height: u32,
    text: &str,
    top_left: [i64; 2],
    scale: u32,
    color: [u8; 3],
) -> Result<(), RenderError> {
    check_scale(scale)?;
    with_canvas(rgba, width, height, |canvas| text::draw_text(canvas, text, top_left, i64::from(scale), color))
}

/// Draws `text` in the preview's label style: dark text on a translucent light backdrop that
/// extends [`LABEL_PADDING_FONT_PIXELS`] × `scale` pixels beyond the text on every side.
pub fn draw_label(
    rgba: &mut [u8],
    width: u32,
    height: u32,
    text: &str,
    top_left: [i64; 2],
    scale: u32,
) -> Result<(), RenderError> {
    check_scale(scale)?;
    with_canvas(rgba, width, height, |canvas| text::draw_label(canvas, text, top_left, i64::from(scale)))
}

/// Antialiased, round-capped segment `line_width` pixels thick between two points in pixel
/// coordinates (pixel centers sit at `.5`), blended at `opacity` (0..=1).
#[allow(clippy::too_many_arguments)] // Mirrors the other helpers: buffer, geometry, then style.
pub fn stroke_segment(
    rgba: &mut [u8],
    width: u32,
    height: u32,
    from: [f64; 2],
    to: [f64; 2],
    line_width: f64,
    color: [u8; 3],
    opacity: f32,
) -> Result<(), RenderError> {
    if !from.iter().chain(&to).all(|coordinate| coordinate.is_finite()) {
        return Err(invalid("segment endpoints", format!("{from:?} -> {to:?}"), "finite coordinates"));
    }
    if !(line_width.is_finite() && line_width > 0.0) {
        return Err(invalid("line_width", line_width.to_string(), "finite and greater than 0"));
    }
    check_opacity(opacity)?;
    with_canvas(rgba, width, height, |canvas| canvas.stroke_segment(from, to, line_width, color, opacity))
}

/// Blends a `size` = `[width, height]` rectangle with its top-left pixel at `top_left`.
#[allow(clippy::too_many_arguments)] // Mirrors the other helpers: buffer, geometry, then style.
pub fn fill_rect(
    rgba: &mut [u8],
    width: u32,
    height: u32,
    top_left: [i64; 2],
    size: [u32; 2],
    color: [u8; 3],
    opacity: f32,
) -> Result<(), RenderError> {
    check_opacity(opacity)?;
    let rect = PixelRect { x: top_left[0], y: top_left[1], width: i64::from(size[0]), height: i64::from(size[1]) };
    with_canvas(rgba, width, height, |canvas| canvas.fill_rect(rect, color, opacity))
}

/// Checks the buffer size and runs `draw` on a canvas over its rows.
fn with_canvas(rgba: &mut [u8], width: u32, height: u32, draw: impl FnOnce(&mut Canvas)) -> Result<(), RenderError> {
    let expected = u64::from(width) * u64::from(height) * 4;
    if rgba.len() as u64 != expected {
        return Err(RenderError::ImageBufferMismatch { width, height, rgba_len: rgba.len() });
    }
    if expected == 0 {
        return Ok(());
    }
    let mut rows: Vec<&mut [u8]> = rgba.chunks_exact_mut(width as usize * 4).collect();
    draw(&mut Canvas::new(&mut rows));
    Ok(())
}

fn check_scale(scale: u32) -> Result<(), RenderError> {
    if (1..=MAXIMUM_TEXT_SCALE).contains(&scale) {
        return Ok(());
    }
    Err(invalid("text scale", scale.to_string(), "an integer in 1..=64"))
}

fn check_opacity(opacity: f32) -> Result<(), RenderError> {
    if (0.0..=1.0).contains(&opacity) {
        return Ok(());
    }
    Err(invalid("opacity", opacity.to_string(), "a number in 0..=1"))
}

fn invalid(parameter: &'static str, value: String, expected: &'static str) -> RenderError {
    RenderError::InvalidAnnotation { parameter, value, expected }
}

#[cfg(test)]
mod tests {
    use super::*;

    const WHITE: [u8; 3] = [255, 255, 255];
    const BLACK: [u8; 3] = [0, 0, 0];

    fn white_buffer(width: u32, height: u32) -> Vec<u8> {
        vec![255; (width * height * 4) as usize]
    }

    fn pixel(rgba: &[u8], width: u32, x: u32, y: u32) -> [u8; 4] {
        let start = ((y * width + x) * 4) as usize;
        rgba[start..start + 4].try_into().unwrap()
    }

    #[test]
    fn draws_on_non_square_buffers_and_clips() {
        let (width, height) = (40, 10);
        let mut rgba = white_buffer(width, height);
        fill_rect(&mut rgba, width, height, [35, -5], [20, 8], BLACK, 1.0).unwrap();
        assert_eq!(pixel(&rgba, width, 39, 2), [0, 0, 0, 255]);
        assert_eq!(pixel(&rgba, width, 34, 2), [255; 4]);
        assert_eq!(pixel(&rgba, width, 39, 3), [255; 4]);
    }

    #[test]
    fn text_lands_within_its_measured_box() {
        let (width, height) = (60, 30);
        let mut rgba = white_buffer(width, height);
        draw_text(&mut rgba, width, height, "20 mm", [3, 4], 2, BLACK).unwrap();
        let [text_width, text_height] = text_size("20 mm", 2);
        for y in 0..height {
            for x in 0..width {
                let is_inside = (3..3 + text_width).contains(&x) && (4..4 + text_height).contains(&y);
                assert!(is_inside || pixel(&rgba, width, x, y) == [255; 4], "ink outside box at ({x}, {y})");
            }
        }
        assert!(rgba.as_chunks::<4>().0.iter().any(|pixel| pixel[0] == 0));
    }

    #[test]
    fn segment_is_antialiased_and_respects_opacity() {
        let (width, height) = (20, 12);
        let mut rgba = white_buffer(width, height);
        stroke_segment(&mut rgba, width, height, [2.0, 6.0], [18.0, 6.0], 2.0, BLACK, 0.5).unwrap();
        assert_eq!(pixel(&rgba, width, 10, 5)[0], 128);
        assert_eq!(pixel(&rgba, width, 10, 2), [255; 4]);
    }

    #[test]
    fn rejects_bad_inputs_naming_the_value() {
        let mut rgba = white_buffer(4, 4);
        let wrong_size = fill_rect(&mut rgba, 5, 4, [0, 0], [1, 1], WHITE, 1.0).unwrap_err();
        assert!(wrong_size.to_string().contains("5x4"), "{wrong_size}");
        let zero_scale = draw_label(&mut rgba, 4, 4, "A", [0, 0], 0).unwrap_err();
        assert!(zero_scale.to_string().contains("scale = 0"), "{zero_scale}");
        let bad_opacity = fill_rect(&mut rgba, 4, 4, [0, 0], [1, 1], WHITE, 1.5).unwrap_err();
        assert!(bad_opacity.to_string().contains("1.5"), "{bad_opacity}");
        let bad_width = stroke_segment(&mut rgba, 4, 4, [0.0, 0.0], [1.0, 1.0], f64::NAN, WHITE, 1.0);
        assert!(bad_width.is_err());
    }
}
