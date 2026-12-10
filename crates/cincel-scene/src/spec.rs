//! Target boxes and colors for parts, measured on reference art: what a model should match. Plain data so
//! the reference reader produces it and scripts read it without knowing about images.

use std::collections::BTreeMap;

/// One part's box in model units. An axis no reference view shows is `None`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PartSpec {
    pub min: [Option<f64>; 3],
    pub max: [Option<f64>; 3],
    /// The part's paint on the art (RGB), when the art shows any.
    pub color: Option<[u8; 3]>,
}

impl PartSpec {
    pub fn size(&self) -> [Option<f64>; 3] {
        std::array::from_fn(|axis| Some(self.max[axis]? - self.min[axis]?))
    }

    pub fn center(&self) -> [Option<f64>; 3] {
        std::array::from_fn(|axis| Some((self.max[axis]? + self.min[axis]?) / 2.0))
    }

    /// The color as `#rrggbb`, the form scripts and files use.
    pub fn color_hex(&self) -> Option<String> {
        self.color.map(|[red, green, blue]| format!("#{red:02x}{green:02x}{blue:02x}"))
    }
}

/// Part name → target box and color.
pub type Spec = BTreeMap<String, PartSpec>;
