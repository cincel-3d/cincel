//! The field tree exactly as a script describes it: hashable, so the graph can cache the solid it
//! makes, and checked once at the boundary so evaluation never meets a bad radius.

use serde::Deserialize;
use std::hash::{Hash, Hasher};

/// A number compared and hashed by its bits (with -0 folded into 0), so equal trees share a cache entry.
#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(transparent)]
pub struct Value(pub f64);

impl Value {
    fn bits(self) -> u64 {
        if self.0 == 0.0 { 0 } else { self.0.to_bits() }
    }
}

impl PartialEq for Value {
    fn eq(&self, other: &Self) -> bool {
        self.bits() == other.bits()
    }
}

impl Eq for Value {}

impl Hash for Value {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.bits().hash(state);
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Axis {
    X,
    Y,
    Z,
}

/// Distances are negative inside. Primitives are centred on the origin; round, cylindrical shapes
/// stand along Z like the mesh kernel's.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase", rename_all_fields = "camelCase", deny_unknown_fields)]
pub enum Field {
    Sphere {
        radius: Value,
    },
    Box {
        size: [Value; 3],
        round: Value,
    },
    Ellipsoid {
        radii: [Value; 3],
    },
    Cylinder {
        radius: Value,
        height: Value,
        round: Value,
    },
    Cone {
        radius_bottom: Value,
        radius_top: Value,
        height: Value,
    },
    Torus {
        major: Value,
        minor: Value,
    },
    Capsule {
        from: [Value; 3],
        to: [Value; 3],
        radius: Value,
    },
    Union {
        first: Box<Field>,
        second: Box<Field>,
        smooth: Value,
    },
    Carve {
        target: Box<Field>,
        tool: Box<Field>,
        smooth: Value,
    },
    Intersect {
        first: Box<Field>,
        second: Box<Field>,
        smooth: Value,
    },
    Move {
        input: Box<Field>,
        offset: [Value; 3],
    },
    /// Degrees about X, then Y, then Z, as shapes rotate.
    Rotate {
        input: Box<Field>,
        degrees: [Value; 3],
    },
    Scale {
        input: Box<Field>,
        factor: Value,
    },
    /// Mirrors the positive side of `axis` onto the negative side.
    Symmetric {
        input: Box<Field>,
        axis: Axis,
    },
    /// Grows the surface outward by `radius`, rounding every edge and corner.
    Round {
        input: Box<Field>,
        radius: Value,
    },
    /// Keeps a wall of `thickness` just inside the surface.
    Shell {
        input: Box<Field>,
        thickness: Value,
    },
    /// Moves the surface by up to `amplitude` with smooth noise of feature size `size`.
    Noise {
        input: Box<Field>,
        amplitude: Value,
        size: Value,
        seed: u32,
    },
}

impl Field {
    /// The first parameter out of range, named by where it sits in the tree.
    pub fn validate(&self) -> Result<(), String> {
        let positive = |name: &str, value: Value| check(name, value, value.0 > 0.0, "> 0");
        let not_negative = |name: &str, value: Value| check(name, value, value.0 >= 0.0, ">= 0");
        let finite = |name: &str, values: &[Value]| {
            values.iter().try_for_each(|value| check(name, *value, value.0.is_finite(), "a finite number"))
        };
        match self {
            Field::Sphere { radius } => positive("sphere radius", *radius),
            Field::Box { size, round } => {
                size.iter().try_for_each(|side| positive("box size", *side))?;
                not_negative("box round", *round)?;
                let smallest = size.iter().map(|side| side.0).fold(f64::INFINITY, f64::min);
                check("box round", *round, round.0 * 2.0 <= smallest, "at most half the smallest side")
            }
            Field::Ellipsoid { radii } => radii.iter().try_for_each(|radius| positive("ellipsoid radius", *radius)),
            Field::Cylinder { radius, height, round } => {
                positive("cylinder radius", *radius)?;
                positive("cylinder height", *height)?;
                not_negative("cylinder round", *round)?;
                check(
                    "cylinder round",
                    *round,
                    round.0 <= radius.0.min(height.0 / 2.0),
                    "at most the radius and half the height",
                )
            }
            Field::Cone { radius_bottom, radius_top, height } => {
                not_negative("cone bottom radius", *radius_bottom)?;
                not_negative("cone top radius", *radius_top)?;
                positive("cone height", *height)?;
                check("cone radii", *radius_bottom, radius_bottom.0 + radius_top.0 > 0.0, "not both zero")
            }
            Field::Torus { major, minor } => {
                positive("torus major radius", *major)?;
                positive("torus minor radius", *minor)
            }
            Field::Capsule { from, to, radius } => {
                finite("capsule end", from)?;
                finite("capsule end", to)?;
                positive("capsule radius", *radius)
            }
            Field::Union { first, second, smooth } | Field::Intersect { first, second, smooth } => {
                not_negative("blend smoothness", *smooth)?;
                first.validate()?;
                second.validate()
            }
            Field::Carve { target, tool, smooth } => {
                not_negative("carve smoothness", *smooth)?;
                target.validate()?;
                tool.validate()
            }
            Field::Move { input, offset } => {
                finite("move offset", offset)?;
                input.validate()
            }
            Field::Rotate { input, degrees } => {
                finite("rotate degrees", degrees)?;
                input.validate()
            }
            Field::Scale { input, factor } => {
                positive("scale factor", *factor)?;
                input.validate()
            }
            Field::Symmetric { input, .. } => input.validate(),
            Field::Round { input, radius } => {
                positive("round radius", *radius)?;
                input.validate()
            }
            Field::Shell { input, thickness } => {
                positive("shell thickness", *thickness)?;
                input.validate()
            }
            Field::Noise { input, amplitude, size, .. } => {
                positive("noise amplitude", *amplitude)?;
                positive("noise size", *size)?;
                input.validate()
            }
        }
    }
}

fn check(name: &str, value: Value, holds: bool, expected: &str) -> Result<(), String> {
    if holds && value.0.is_finite() {
        return Ok(());
    }
    Err(format!("{name} is {}; expected {expected}", value.0))
}
