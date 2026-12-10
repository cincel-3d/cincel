//! A box sure to hold the whole solid, so meshing samples only where the surface can be.

use crate::compile::{apply, axis_index, rotation};
use crate::field::Field;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Bounds {
    pub min: [f64; 3],
    pub max: [f64; 3],
}

impl Bounds {
    fn centred(half: [f64; 3]) -> Self {
        Self { min: half.map(|value| -value), max: half }
    }

    pub fn grown(self, margin: f64) -> Self {
        Self { min: self.min.map(|value| value - margin), max: self.max.map(|value| value + margin) }
    }

    fn union(self, other: Self) -> Self {
        Self {
            min: [0, 1, 2].map(|axis| self.min[axis].min(other.min[axis])),
            max: [0, 1, 2].map(|axis| self.max[axis].max(other.max[axis])),
        }
    }

    fn intersection(self, other: Self) -> Self {
        Self {
            min: [0, 1, 2].map(|axis| self.min[axis].max(other.min[axis])),
            max: [0, 1, 2].map(|axis| self.max[axis].min(other.max[axis])),
        }
    }

    /// True when no point lies inside: the field describes no solid.
    pub fn is_empty(&self) -> bool {
        (0..3).any(|axis| self.min[axis] >= self.max[axis])
    }

    pub fn size(&self) -> [f64; 3] {
        [0, 1, 2].map(|axis| self.max[axis] - self.min[axis])
    }

    pub fn of(field: &Field) -> Self {
        match field {
            Field::Sphere { radius } => Self::centred([radius.0; 3]),
            Field::Box { size, .. } => Self::centred(size.map(|side| side.0 / 2.0)),
            Field::Ellipsoid { radii } => Self::centred(radii.map(|radius| radius.0)),
            Field::Cylinder { radius, height, .. } => Self::centred([radius.0, radius.0, height.0 / 2.0]),
            Field::Cone { radius_bottom, radius_top, height } => {
                let radius = radius_bottom.0.max(radius_top.0);
                Self::centred([radius, radius, height.0 / 2.0])
            }
            Field::Torus { major, minor } => Self::centred([major.0 + minor.0, major.0 + minor.0, minor.0]),
            Field::Capsule { from, to, radius } => {
                let ends = Self {
                    min: [0, 1, 2].map(|axis| from[axis].0.min(to[axis].0)),
                    max: [0, 1, 2].map(|axis| from[axis].0.max(to[axis].0)),
                };
                ends.grown(radius.0)
            }
            // A smooth union bulges by at most a quarter of its smoothness where the two meet.
            Field::Union { first, second, smooth } => Self::of(first).union(Self::of(second)).grown(smooth.0 / 4.0),
            // Carving and intersecting only ever remove material.
            Field::Carve { target, .. } => Self::of(target),
            Field::Intersect { first, second, .. } => Self::of(first).intersection(Self::of(second)),
            Field::Move { input, offset } => {
                let inner = Self::of(input);
                Self {
                    min: [0, 1, 2].map(|axis| inner.min[axis] + offset[axis].0),
                    max: [0, 1, 2].map(|axis| inner.max[axis] + offset[axis].0),
                }
            }
            Field::Rotate { input, degrees } => Self::of(input).rotated(degrees.map(|value| value.0)),
            Field::Scale { input, factor } => {
                let inner = Self::of(input);
                Self { min: inner.min.map(|value| value * factor.0), max: inner.max.map(|value| value * factor.0) }
            }
            Field::Symmetric { input, axis } => {
                let mut inner = Self::of(input);
                let axis = axis_index(*axis);
                let reach = inner.max[axis].max(0.0);
                inner.min[axis] = -reach;
                inner.max[axis] = reach;
                inner
            }
            Field::Round { input, radius } => Self::of(input).grown(radius.0),
            Field::Shell { input, .. } => Self::of(input),
            Field::Noise { input, amplitude, .. } => Self::of(input).grown(amplitude.0),
        }
    }

    fn rotated(self, degrees: [f64; 3]) -> Self {
        let matrix = rotation(degrees);
        let corners = (0..8).map(|corner| {
            let point = [0, 1, 2].map(|axis| if corner >> axis & 1 == 0 { self.min[axis] } else { self.max[axis] });
            apply(&matrix, point)
        });
        let start = Self { min: [f64::INFINITY; 3], max: [f64::NEG_INFINITY; 3] };
        corners.fold(start, |bounds, point| bounds.union(Self { min: point, max: point }))
    }
}
