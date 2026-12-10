//! sRGB-to-linear color conversion: Cincel materials are authored in sRGB, while glTF stores
//! `baseColorFactor` in linear space.

/// Encoded values at or below this lie on the linear toe of the sRGB curve (IEC 61966-2-1).
const SRGB_LINEAR_TOE_END: f64 = 0.04045;
const SRGB_TOE_SLOPE: f64 = 12.92;
const SRGB_CURVE_OFFSET: f64 = 0.055;
const SRGB_CURVE_SCALE: f64 = 1.055;
const SRGB_CURVE_EXPONENT: f64 = 2.4;

/// Decodes one sRGB-encoded channel in 0..=1 to linear light.
pub(crate) fn srgb_to_linear(encoded: f32) -> f32 {
    // Computed in f64 so the round trip through the power curve adds no visible error.
    let encoded = f64::from(encoded);
    let linear = if encoded <= SRGB_LINEAR_TOE_END {
        encoded / SRGB_TOE_SLOPE
    } else {
        ((encoded + SRGB_CURVE_OFFSET) / SRGB_CURVE_SCALE).powf(SRGB_CURVE_EXPONENT)
    };
    linear as f32
}

/// Converts an sRGB color with straight alpha to linear RGB; alpha is coverage, not light, so it stays as is.
pub(crate) fn linear_base_color(srgb: [f32; 4]) -> [f32; 4] {
    let [red, green, blue, alpha] = srgb;
    [srgb_to_linear(red), srgb_to_linear(green), srgb_to_linear(blue), alpha]
}

#[cfg(test)]
mod tests {
    use super::*;

    const TOLERANCE: f32 = 1e-6;

    #[test]
    fn endpoints_are_preserved() {
        assert_eq!(srgb_to_linear(0.0), 0.0);
        assert!((srgb_to_linear(1.0) - 1.0).abs() < TOLERANCE);
    }

    #[test]
    fn toe_is_linear() {
        assert!((srgb_to_linear(0.04) - 0.04 / 12.92).abs() < TOLERANCE);
    }

    #[test]
    fn mid_gray_matches_reference() {
        // sRGB 0.5 decodes to 0.21404114 (reference value of the IEC 61966-2-1 curve).
        assert!((srgb_to_linear(0.5) - 0.214_041_14).abs() < TOLERANCE);
    }

    #[test]
    fn alpha_is_not_converted() {
        let linear = linear_base_color([0.5, 0.5, 0.5, 0.5]);
        assert_eq!(linear[3], 0.5);
    }
}
