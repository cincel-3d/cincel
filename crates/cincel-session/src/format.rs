//! Compact number formatting for reports: every character an agent reads costs tokens.

/// Decimals kept for lengths; 0.001 of a millimetre is below anything a game asset needs.
const LENGTH_DECIMALS: usize = 3;
/// Significant digits kept for volumes and areas, which span many orders of magnitude.
const VOLUME_DIGITS: i32 = 4;

/// `12`, `12.5`, `0.125`: fixed decimals with trailing zeros removed.
pub(crate) fn length(value: f64) -> String {
    let text = format!("{value:.LENGTH_DECIMALS$}");
    let trimmed = text.trim_end_matches('0').trim_end_matches('.');
    if trimmed == "-0" { "0".to_string() } else { trimmed.to_string() }
}

pub(crate) fn volume(value: f64) -> String {
    if value == 0.0 || !value.is_finite() {
        return length(value);
    }
    let magnitude = value.abs().log10().floor() as i32;
    let decimals = (VOLUME_DIGITS - 1 - magnitude).max(0) as usize;
    let factor = 10f64.powi(magnitude - VOLUME_DIGITS + 1);
    let rounded = if magnitude >= VOLUME_DIGITS { (value / factor).round() * factor } else { value };
    length_with(rounded, decimals)
}

fn length_with(value: f64, decimals: usize) -> String {
    let text = format!("{value:.decimals$}");
    if !text.contains('.') {
        return text;
    }
    text.trim_end_matches('0').trim_end_matches('.').to_string()
}

pub(crate) fn size(size: [f64; 3]) -> String {
    size.map(length).join("x")
}

pub(crate) fn point(point: [f64; 3]) -> String {
    format!("[{}]", point.map(length).join(","))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lengths_drop_trailing_zeros() {
        assert_eq!(length(12.0), "12");
        assert_eq!(length(12.5), "12.5");
        assert_eq!(length(-0.0001), "0");
    }

    #[test]
    fn volumes_keep_four_significant_digits() {
        assert_eq!(volume(123456.7), "123500");
        assert_eq!(volume(12.34567), "12.35");
    }
}
