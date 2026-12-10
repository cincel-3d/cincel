//! Text layout and drawing with the built-in font, and labels on a translucent backdrop.

use super::canvas::{Canvas, PixelRect};
use super::font::{CAP_HEIGHT, CELL_HEIGHT, GLYPH_WIDTH, glyph_for, has_descender};
use crate::style::{self, Srgb};

/// One blank column separates neighboring glyphs.
const GLYPH_ADVANCE: i64 = GLYPH_WIDTH as i64 + 1;
/// Backdrop margin around label text, in font pixels.
pub(crate) const LABEL_PADDING: i64 = 2;

/// `[width, height]` in pixels; height includes descender rows only when the text has them.
pub(crate) fn text_size(text: &str, scale: i64) -> [i64; 2] {
    let count = text.chars().count() as i64;
    let width = (count * GLYPH_ADVANCE - 1).max(0) * scale;
    let rows = if has_descender(text) { CELL_HEIGHT } else { CAP_HEIGHT };
    [width, rows as i64 * scale]
}

/// Draws `text` with each font pixel as a `scale` × `scale` block.
pub(crate) fn draw_text(canvas: &mut Canvas, text: &str, top_left: [i64; 2], scale: i64, color: Srgb) {
    for (index, character) in text.chars().enumerate() {
        let left = top_left[0] + index as i64 * GLYPH_ADVANCE * scale;
        for (row, bits) in glyph_for(character).iter().enumerate() {
            for column in 0..GLYPH_WIDTH {
                if bits >> (GLYPH_WIDTH - 1 - column) & 1 == 0 {
                    continue;
                }
                let block = PixelRect {
                    x: left + column as i64 * scale,
                    y: top_left[1] + row as i64 * scale,
                    width: scale,
                    height: scale,
                };
                canvas.fill_rect(block, color, 1.0);
            }
        }
    }
}

/// Text on a translucent backdrop, so it stays legible over the model.
pub(crate) fn draw_label(canvas: &mut Canvas, text: &str, top_left: [i64; 2], scale: i64) {
    let [width, height] = text_size(text, scale);
    canvas.fill_rect(padded(top_left, [width, height], scale), style::LABEL_BACKDROP, style::LABEL_BACKDROP_OPACITY);
    draw_text(canvas, text, top_left, scale, style::TEXT);
}

/// Backdrop rectangle for content of `size` at `top_left`.
pub(crate) fn padded(top_left: [i64; 2], size: [i64; 2], scale: i64) -> PixelRect {
    let padding = LABEL_PADDING * scale;
    PixelRect {
        x: top_left[0] - padding,
        y: top_left[1] - padding,
        width: size[0] + 2 * padding,
        height: size[1] + 2 * padding,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn size_counts_advance_without_trailing_gap() {
        assert_eq!(text_size("AB", 1), [11, 7]);
        assert_eq!(text_size("gy", 2), [22, 18]);
        assert_eq!(text_size("", 3), [0, 21]);
    }
}
