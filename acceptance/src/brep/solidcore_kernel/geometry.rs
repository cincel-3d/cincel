//! Placements, primitives and profile curves in solidcore terms, built from the suite's specs.

use super::{Built, failure};
use crate::brep::sketch::{self, PlanarLoop, Segment};
use crate::brep::spec;
use solidcore::curve::curve::Curve;
use solidcore::geom::axis2_placement::Axis2Placement;
use solidcore::math::{Point3, Vec3};
use solidcore::primitive::api_curves::{create_arc, create_line_segment};
use solidcore::primitive::api_primitives::{create_box, create_cylinder};
use solidcore::topology::brep::p5;
use solidcore::{Brep, Kernel};

/// A plane frame: local (u, v, w) map to `origin + u·x + v·y + w·(x × y)`.
#[derive(Debug, Clone, Copy)]
pub struct Frame {
    pub origin: Point3,
    pub x: Vec3,
    pub y: Vec3,
}

impl Frame {
    pub fn at(origin: [f64; 3], x: [f64; 3], y: [f64; 3]) -> Self {
        Self { origin: point(origin), x: point(x).unitize_or_z(), y: point(y).unitize_or_z() }
    }

    /// The frame whose local z runs along `axis`.
    pub fn along(origin: [f64; 3], axis: [f64; 3]) -> Self {
        let z = point(axis).unitize_or_z();
        let helper = if z.x.abs() < 0.9 { Vec3::X } else { Vec3::Y };
        let x = (helper - z * helper.dot(z)).unitize_or_z();
        Self { origin: point(origin), x, y: z.cross(x) }
    }

    /// The xz plane through `origin`: u along x, v along z.
    pub fn xz(origin: [f64; 3]) -> Self {
        Self::at(origin, [1.0, 0.0, 0.0], [0.0, 0.0, 1.0])
    }

    pub fn map(&self, [u, v]: [f64; 2]) -> Point3 {
        self.origin + self.x * u + self.y * v
    }

    pub fn placement(&self) -> Axis2Placement {
        Axis2Placement::new(self.origin, self.x, self.y)
    }
}

pub fn point([x, y, z]: [f64; 3]) -> Point3 {
    Point3::new(x, y, z)
}

/// The suite's rigid motion: rotation about `ROTATION_AXIS`, then `TRANSLATION`.
pub fn rigid_motion() -> Frame {
    let axis = point(spec::ROTATION_AXIS).unitize_or_z();
    let rotate = |v: Vec3| {
        let (sin, cos) = spec::ROTATION_ANGLE.sin_cos();
        v * cos + axis.cross(v) * sin + axis * (axis.dot(v) * (1.0 - cos))
    };
    Frame { origin: point(spec::TRANSLATION), x: rotate(Vec3::X), y: rotate(Vec3::Y) }
}

/// Moves a body built in local coordinates of `frame` into place.
pub fn place(k: &mut Kernel, mut body: Brep, frame: &Frame) -> Built<Brep> {
    p5::transform(k, &mut body, &frame.placement(), None, false).map_err(failure)?;
    Ok(body)
}

pub fn cuboid(k: &mut Kernel, min: [f64; 3], max: [f64; 3]) -> Built<Brep> {
    create_box(k, point(min), max[0] - min[0], max[1] - min[1], max[2] - min[2]).map_err(failure)
}

/// A solid cylinder from `base` along `axis` (need not be unit) for `length`.
pub fn cylinder(k: &mut Kernel, base: [f64; 3], axis: [f64; 3], radius: f64, length: f64) -> Built<Brep> {
    if axis == [0.0, 0.0, 1.0] {
        return create_cylinder(k, point(base), radius, length).map_err(failure);
    }
    let local = create_cylinder(k, Point3::new(0.0, 0.0, 0.0), radius, length).map_err(failure)?;
    place(k, local, &Frame::along(base, axis))
}

/// A z cylinder through a slab z ∈ [bottom, top], overshooting both faces.
pub fn through_cylinder(k: &mut Kernel, center: [f64; 2], radius: f64, bottom: f64, top: f64) -> Built<Brep> {
    let base = [center[0], center[1], bottom - spec::OVERSHOOT];
    cylinder(k, base, [0.0, 0.0, 1.0], radius, top - bottom + 2.0 * spec::OVERSHOOT)
}

/// The curves of a closed sketch loop laid in `frame`.
pub fn loop_curves(profile: &PlanarLoop, frame: &Frame) -> Built<Vec<Curve>> {
    profile
        .spans()
        .map(|(from, segment)| match segment {
            Segment::Line { to } => {
                create_line_segment(frame.map(from), frame.map(to)).map(Curve::from).map_err(failure)
            }
            Segment::Arc { via, to } => arc_curve(from, via, to, frame),
        })
        .collect()
}

/// solidcore makes arcs counter-clockwise in the xy plane only: build there, then place it.
fn arc_curve(from: [f64; 2], via: [f64; 2], to: [f64; 2], frame: &Frame) -> Built<Curve> {
    let (center, radius, start, sweep) = sketch::arc_geometry(from, via, to);
    let (first, last) = if sweep > 0.0 { (start, start + sweep) } else { (start + sweep, start) };
    let local_center = Point3::new(center[0], center[1], 0.0);
    let mut arc = create_arc(local_center, radius, first.to_degrees(), last.to_degrees()).map_err(failure)?;
    arc.transform(&frame.placement(), None).map_err(failure)?;
    Ok(Curve::from(arc))
}

/// Borrowed views of owned curves, as solidcore's sweep entry points take them.
pub fn views(curves: &[Curve]) -> Vec<Option<&Curve>> {
    curves.iter().map(Some).collect()
}
