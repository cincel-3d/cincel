//! Sketch planes and loops: how the script's 2D outlines become arris profile loops.

use crate::error::BrepError;
use arris::geom::{ProfileLoop, ProfileSegment};
use arris::math::{Frame, Point2, Point3, Vec3};

const MIN_POLYGON_POINTS: usize = 3;

pub(crate) mod plane {
    use super::*;

    /// The XZ half-plane revolve profiles are drawn in: u = radius along +X, v = z.
    pub fn meridian() -> Frame {
        frame(Point3::origin(), Vec3::new(0.0, -1.0, 0.0), Vec3::x())
    }

    /// The plane z = `height` with u = x and v = y.
    pub fn horizontal(height: f64) -> Frame {
        frame(Point3::new(0.0, 0.0, height), Vec3::z(), Vec3::x())
    }

    pub(crate) fn frame(origin: Point3, normal: Vec3, x_hint: Vec3) -> Frame {
        // Every caller passes a unit normal and an x hint perpendicular to it.
        Frame::new(origin, normal, x_hint).expect("fixed sketch frame is orthogonal")
    }
}

/// A closed polygon; the closing segment back to the first point is implied.
pub(crate) fn polygon_loop(operation: &'static str, points: &[[f64; 2]]) -> Result<ProfileLoop, BrepError> {
    if points.len() < MIN_POLYGON_POINTS || points.iter().flatten().any(|value| !value.is_finite()) {
        return Err(BrepError::InvalidParameter {
            operation,
            parameter: "outline",
            value: format!("{} points", points.len()),
            expected: "at least 3 finite points",
        });
    }
    let at = |[u, v]: [f64; 2]| Point2::new(u, v);
    let mut segments: Vec<ProfileSegment> =
        points[1..].iter().map(|point| ProfileSegment::LineTo(at(*point))).collect();
    segments.push(ProfileSegment::LineTo(at(points[0])));
    Ok(ProfileLoop::Path { start: at(points[0]), segments })
}
