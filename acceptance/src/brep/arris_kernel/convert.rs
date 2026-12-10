//! Turns the suite's kernel-neutral geometry into arris types, and arris errors into failures.

use crate::brep::kernel::Failure;
use crate::brep::sketch::{PlanarLoop, Segment};
use crate::brep::spec;
use arris::Control;
use arris::geom::{Profile, ProfileLoop, ProfileSegment};
use arris::math::nalgebra::{Unit, UnitQuaternion};
use arris::math::{Axis, Frame, Isometry, Point2, Point3, Vec3};
use arris::ops::{OpError, primitive_box, primitive_cylinder};
use arris::topo::{Body, Model};

/// No poll and no step budget: every operation runs to its end.
pub const UNLIMITED: Control<'static> = Control::NONE;

impl From<OpError> for Failure {
    fn from(error: OpError) -> Self {
        match error {
            OpError::Internal(_) | OpError::InvalidInput { .. } | OpError::Interrupted(_) => {
                Failure::Error(error.to_string())
            }
            refusal => Failure::Refused(refusal.to_string()),
        }
    }
}

pub fn point([x, y, z]: [f64; 3]) -> Point3 {
    Point3::new(x, y, z)
}

pub fn vector([x, y, z]: [f64; 3]) -> Vec3 {
    Vec3::new(x, y, z)
}

pub fn axis(origin: [f64; 3], direction: [f64; 3]) -> Result<Axis, Failure> {
    Axis::new(point(origin), vector(direction))
        .map_err(|error| Failure::Error(format!("eje {origin:?} → {direction:?} no válido: {error}")))
}

pub fn frame(origin: [f64; 3], normal: [f64; 3], x_hint: [f64; 3]) -> Result<Frame, Failure> {
    Frame::new(point(origin), vector(normal), vector(x_hint))
        .map_err(|error| Failure::Error(format!("plano en {origin:?} normal {normal:?} no válido: {error}")))
}

/// The xz plane with u = x and v = z (its normal is -y), where the L and the bowl are drawn.
pub fn xz_plane() -> Result<Frame, Failure> {
    frame([0.0; 3], [0.0, -1.0, 0.0], [1.0, 0.0, 0.0])
}

/// A plane parallel to xy at height `z`, with u = x and v = y.
pub fn xy_plane_at(z: f64) -> Result<Frame, Failure> {
    frame([0.0, 0.0, z], [0.0, 0.0, 1.0], [1.0, 0.0, 0.0])
}

pub fn profile_loop(outline: &PlanarLoop) -> ProfileLoop {
    let at = |[u, v]: [f64; 2]| Point2::new(u, v);
    let segments = outline
        .segments
        .iter()
        .map(|segment| match *segment {
            Segment::Line { to } => ProfileSegment::LineTo(at(to)),
            Segment::Arc { via, to } => ProfileSegment::ArcTo { to: at(to), via: at(via) },
        })
        .collect();
    ProfileLoop::Path { start: at(outline.start), segments }
}

pub fn circle_loop(radius: f64) -> ProfileLoop {
    ProfileLoop::Circle { center: Point2::origin(), radius }
}

pub fn profile(plane: Frame, outer: ProfileLoop) -> Profile {
    Profile { plane, outer, holes: Vec::new() }
}

/// The suite's rigid motion: the rotation about `ROTATION_AXIS`, then the translation.
pub fn rigid_motion() -> Isometry {
    let rotation_axis = Unit::new_normalize(vector(spec::ROTATION_AXIS));
    Isometry::new(UnitQuaternion::from_axis_angle(&rotation_axis, spec::ROTATION_ANGLE), vector(spec::TRANSLATION))
}

/// A turn of `angle` radians about the z axis through the origin.
pub fn turn_about_z(angle: f64) -> Isometry {
    Isometry::from_rotation(UnitQuaternion::from_axis_angle(&Vec3::z_axis(), angle))
}

pub fn box_between(model: &mut Model, min: [f64; 3], max: [f64; 3]) -> Result<Body, Failure> {
    Ok(primitive_box(model, point(min), point(max), &UNLIMITED)?.0)
}

pub fn cylinder(
    model: &mut Model,
    base: [f64; 3],
    direction: [f64; 3],
    radius: f64,
    height: f64,
) -> Result<Body, Failure> {
    Ok(primitive_cylinder(model, axis(base, direction)?, radius, height, &UNLIMITED)?.0)
}

/// A z cylinder starting `OVERSHOOT` below `bottom` and ending `OVERSHOOT` above `top`.
pub fn through_z(model: &mut Model, center: [f64; 2], radius: f64, bottom: f64, top: f64) -> Result<Body, Failure> {
    let base = [center[0], center[1], bottom - spec::OVERSHOOT];
    cylinder(model, base, [0.0, 0.0, 1.0], radius, top - bottom + 2.0 * spec::OVERSHOOT)
}
