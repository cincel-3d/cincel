//! How finely curves are faceted: chosen from a maximum chord error so small holes stay light and
//! large cylinders stay round, instead of one global segment count.

use std::f64::consts::PI;

/// Segment counts are rounded up to a multiple of this so quarter turns land on vertices,
/// which keeps axis-aligned cuts through round parts clean.
const SEGMENT_MULTIPLE: u32 = 4;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Resolution {
    /// Largest allowed distance between a true circle and its facets, in model units.
    pub max_chord_error: f64,
    pub min_segments: u32,
    pub max_segments: u32,
}

impl Default for Resolution {
    /// Tuned for game assets in millimetres: a 3 mm radius hole gets 28 sides, a 50 mm drum 112.
    fn default() -> Self {
        Self { max_chord_error: 0.02, min_segments: 8, max_segments: 256 }
    }
}

impl Resolution {
    pub fn segments_for_radius(&self, radius: f64) -> u32 {
        let ratio = (1.0 - self.max_chord_error / radius).clamp(-1.0, 1.0);
        let ideal = if ratio <= -1.0 { f64::from(self.min_segments) } else { PI / ratio.acos() };
        let bounded = (ideal.ceil() as u32).clamp(self.min_segments, self.max_segments);
        bounded.div_ceil(SEGMENT_MULTIPLE) * SEGMENT_MULTIPLE
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn larger_radii_get_more_segments() {
        let resolution = Resolution::default();
        assert!(resolution.segments_for_radius(50.0) > resolution.segments_for_radius(3.0));
    }

    #[test]
    fn segments_are_multiples_of_four_within_bounds() {
        let resolution = Resolution::default();
        for radius in [0.001, 0.5, 3.0, 50.0, 1e6] {
            let segments = resolution.segments_for_radius(radius);
            assert_eq!(segments % SEGMENT_MULTIPLE, 0, "radius {radius}");
            assert!((resolution.min_segments..=resolution.max_segments).contains(&segments));
        }
    }
}
