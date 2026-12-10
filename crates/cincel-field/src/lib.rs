//! Implicit solids for organic shapes: a tree of signed-distance primitives, smooth blends and
//! modifiers, compiled for fast evaluation, with conservative bounds for meshing.

mod bounds;
mod compile;
mod field;
mod noise;
mod primitives;

pub use bounds::Bounds;
pub use compile::Program;
pub use field::{Axis, Field, Value};
