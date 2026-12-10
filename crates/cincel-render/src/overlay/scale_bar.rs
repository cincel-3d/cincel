//! Scale bar: the largest round length (1, 2 or 5 × 10ⁿ scene units) that fits in a fraction of
//! the tile, drawn with end ticks and a label such as "50 mm".

use super::canvas::{Canvas, PixelRect};
use super::text::{draw_text, padded, text_size};
use crate::style;
use cincel_scene::Units;

/// The bar never spans more than this fraction of the tile width.
const MAXIMUM_TILE_FRACTION: f64 = 0.3;
/// Tried largest first within each power of ten.
const MANTISSAS: [u32; 3] = [5, 2, 1];
const SMALLEST_EXPONENT: i32 = -9;
const LARGEST_EXPONENT: i32 = 12;
const TICK_HEIGHT_FONT_PIXELS: i64 = 3;
const LABEL_GAP_FONT_PIXELS: i64 = 2;

/// `mantissa × 10^exponent` scene units.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct RoundLength {
    mantissa: u32,
    exponent: i32,
}

impl RoundLength {
    fn largest_within(limit: f64) -> Option<Self> {
        (SMALLEST_EXPONENT..=LARGEST_EXPONENT)
            .rev()
            .flat_map(|exponent| MANTISSAS.map(|mantissa| RoundLength { mantissa, exponent }))
            .find(|candidate| candidate.value() <= limit)
    }

    /// Built from exact powers of ten so the value is identical on every platform.
    fn value(self) -> f64 {
        let power = (0..self.exponent.unsigned_abs()).fold(1.0, |power, _| power * 10.0);
        let mantissa = f64::from(self.mantissa);
        if self.exponent >= 0 { mantissa * power } else { mantissa / power }
    }

    /// Decimal text built from the digits, never from float formatting: "500", "0.02".
    fn text(self) -> String {
        let digits = self.mantissa.to_string();
        match usize::try_from(self.exponent) {
            Ok(zeros) => format!("{digits}{}", "0".repeat(zeros)),
            Err(_) => {
                let leading_zeros = self.exponent.unsigned_abs() as usize - 1;
                format!("0.{}{digits}", "0".repeat(leading_zeros))
            }
        }
    }
}

pub(super) fn draw(canvas: &mut Canvas, pixels_per_unit: f64, units: Units, scale: i64, inset: i64) {
    let Some(length) = RoundLength::largest_within(canvas.width() as f64 * MAXIMUM_TILE_FRACTION / pixels_per_unit)
    else {
        return;
    };
    let bar_width = (length.value() * pixels_per_unit).round() as i64;
    let label = format!("{} {}", length.text(), units.symbol());
    let [label_width, label_height] = text_size(&label, scale);
    let tick_height = TICK_HEIGHT_FONT_PIXELS * scale;
    let bar_top = canvas.height() - inset - scale;
    let label_top = bar_top - tick_height - LABEL_GAP_FONT_PIXELS * scale - label_height;
    let content = [bar_width.max(label_width), canvas.height() - inset - label_top];
    canvas.fill_rect(padded([inset, label_top], content, scale), style::LABEL_BACKDROP, style::LABEL_BACKDROP_OPACITY);
    let bar = PixelRect { x: inset, y: bar_top, width: bar_width, height: scale };
    canvas.fill_rect(bar, style::TEXT, 1.0);
    for tick_left in [inset, inset + bar_width - scale] {
        let tick = PixelRect { x: tick_left, y: bar_top - tick_height, width: scale, height: tick_height };
        canvas.fill_rect(tick, style::TEXT, 1.0);
    }
    draw_text(canvas, &label, [inset, label_top], scale, style::TEXT);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pick(limit: f64) -> (String, f64) {
        let length = RoundLength::largest_within(limit).unwrap();
        (length.text(), length.value())
    }

    #[test]
    fn picks_the_largest_round_length_that_fits() {
        assert_eq!(pick(37.0), ("20".into(), 20.0));
        assert_eq!(pick(50.0), ("50".into(), 50.0));
        assert_eq!(pick(1999.0), ("1000".into(), 1000.0));
        assert_eq!(pick(0.7), ("0.5".into(), 0.5));
        assert_eq!(pick(0.019), ("0.01".into(), 0.01));
    }

    #[test]
    fn rejects_lengths_outside_the_supported_range() {
        assert_eq!(RoundLength::largest_within(1e-12), None);
        assert_eq!(RoundLength::largest_within(f64::NAN), None);
    }
}
