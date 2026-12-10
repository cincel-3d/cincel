//! sRGB ↔ linear conversion built from IEEE basic operations only, so colors are bit-identical on
//! every platform (`powf` comes from the platform's math library and may differ in the last bit).

use std::sync::OnceLock;

/// Linear values are quantized to this many steps before encoding; at the dark end one step is
/// under a quarter of an 8-bit sRGB level, so the table never visibly bands.
const ENCODE_TABLE_SIZE: usize = 16384;
/// Newton steps for the roots below; more than enough to converge from the exponent-halving guess
/// to full `f64` precision, and fixed so the result never depends on a data-dependent stop.
const NEWTON_ITERATIONS: u32 = 24;
const SRGB_LINEAR_SEGMENT_END: f32 = 0.04045;
const LINEAR_SEGMENT_END: f64 = 0.003_130_8;
const LINEAR_SEGMENT_SLOPE: f64 = 12.92;
const CURVE_OFFSET: f64 = 0.055;
const CURVE_SCALE: f64 = 1.055;
const MAXIMUM_CHANNEL: f64 = 255.0;

/// Decodes one sRGB channel in 0..=1 to linear light.
pub(crate) fn srgb_to_linear(channel: f32) -> f32 {
    if channel <= SRGB_LINEAR_SEGMENT_END {
        return (f64::from(channel) / LINEAR_SEGMENT_SLOPE) as f32;
    }
    let base = (f64::from(channel) + CURVE_OFFSET) / CURVE_SCALE;
    // base^2.4 = base² · (base²)^(1/5)
    let squared = base * base;
    (squared * nth_root(squared, 5)) as f32
}

pub(crate) fn srgb8_to_linear(color: [u8; 3]) -> [f32; 3] {
    color.map(|channel| srgb_to_linear(f32::from(channel) / MAXIMUM_CHANNEL as f32))
}

/// Encodes linear light (clamped to 0..=1) to 8-bit sRGB channels through a shared table.
#[derive(Clone, Copy)]
pub(crate) struct SrgbEncoder {
    table: &'static [u8],
}

impl SrgbEncoder {
    pub fn shared() -> Self {
        Self { table: ENCODE_TABLE.get_or_init(build_encode_table) }
    }

    pub fn encode(self, linear: f32) -> u8 {
        let position = linear.clamp(0.0, 1.0) * (ENCODE_TABLE_SIZE - 1) as f32 + 0.5;
        self.table[position as usize]
    }
}

static ENCODE_TABLE: OnceLock<Vec<u8>> = OnceLock::new();

fn build_encode_table() -> Vec<u8> {
    (0..ENCODE_TABLE_SIZE)
        .map(|step| {
            let linear = step as f64 / (ENCODE_TABLE_SIZE - 1) as f64;
            (linear_to_srgb(linear) * MAXIMUM_CHANNEL + 0.5) as u8
        })
        .collect()
}

fn linear_to_srgb(linear: f64) -> f64 {
    if linear <= LINEAR_SEGMENT_END {
        return linear * LINEAR_SEGMENT_SLOPE;
    }
    // linear^(1/2.4) = linear^(5/12) = c · c^(1/4) with c = linear^(1/3)
    let cube_root = nth_root(linear, 3);
    CURVE_SCALE * cube_root * cube_root.sqrt().sqrt() - CURVE_OFFSET
}

/// Positive real root by Newton's method, starting from a guess that divides the binary exponent.
fn nth_root(value: f64, degree: u32) -> f64 {
    if value <= 0.0 {
        return 0.0;
    }
    let one_bits = 1.0_f64.to_bits() as i64;
    let guess_bits = one_bits + (value.to_bits() as i64 - one_bits) / i64::from(degree);
    let mut root = f64::from_bits(guess_bits as u64);
    let degree_float = f64::from(degree);
    for _ in 0..NEWTON_ITERATIONS {
        let mut power = 1.0;
        for _ in 1..degree {
            power *= root;
        }
        root = ((degree_float - 1.0) * root + value / power) / degree_float;
    }
    root
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn roots_are_accurate() {
        assert!((nth_root(27.0, 3) - 3.0).abs() < 1e-12);
        assert!((nth_root(1e-12, 3) - 1e-4).abs() < 1e-16);
        assert!((nth_root(32.0, 5) - 2.0).abs() < 1e-12);
    }

    #[test]
    fn round_trips_every_8_bit_level() {
        for level in 0..=255u8 {
            let linear = srgb_to_linear(f32::from(level) / 255.0);
            assert_eq!(SrgbEncoder::shared().encode(linear), level, "level {level} via {linear}");
        }
    }
}
