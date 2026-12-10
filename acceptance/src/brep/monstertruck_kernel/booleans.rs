//! Monstertruck's two-operand booleans (cut, fuse, common, half-space clip) with their typed
//! errors mapped to suite failures.

use crate::brep::kernel::Failure;
use monstertruck::modeling::{Matrix4, Solid};
use monstertruck::solid::{self as shape_ops, ShapeOpsError};

/// Chord tolerance (mm) monstertruck approximates intersection curves to. Measured on this
/// suite: 0.05 already refuses a plain through hole and 0.01 the 4 × 4 bolt pattern; 0.002 builds
/// every boolean those do, at roughly 3–5× their time.
pub const BOOLEAN_TOLERANCE: f64 = 0.002;

fn refusal(operation: &str, error: ShapeOpsError) -> Failure {
    Failure::Refused(format!("{operation}: {error}"))
}

pub fn cut(target: &Solid, tool: &Solid) -> Result<Solid, Failure> {
    shape_ops::difference(target, tool, BOOLEAN_TOLERANCE).map_err(|error| refusal("difference", error))
}

pub fn fuse(a: &Solid, b: &Solid) -> Result<Solid, Failure> {
    shape_ops::or(a, b, BOOLEAN_TOLERANCE).map_err(|error| refusal("or", error))
}

pub fn common(a: &Solid, b: &Solid) -> Result<Solid, Failure> {
    shape_ops::and(a, b, BOOLEAN_TOLERANCE).map_err(|error| refusal("and", error))
}

/// `target` minus every tool, one cut after another: monstertruck has no multi-tool cut.
pub fn cut_all(target: Solid, tools: &[Solid]) -> Result<Solid, Failure> {
    tools.iter().try_fold(target, |body, tool| cut(&body, tool))
}

/// The part of `solid` on one side of the plane `world_to_clip` sends to z = 0.
pub fn clip(solid: &Solid, world_to_clip: Matrix4, keep_positive_side: bool) -> Result<Solid, Failure> {
    shape_ops::clip_half_space_z(solid, world_to_clip, keep_positive_side, BOOLEAN_TOLERANCE)
        .map_err(|error| refusal("clip_half_space_z", error))
}
