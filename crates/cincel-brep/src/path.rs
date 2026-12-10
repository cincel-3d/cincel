//! Sweep paths as the agent writes them — points with rounded bends, a smooth curve through
//! points, or a helix — turned into arris paths, plus the plane a profile starts on.

use crate::error::BrepError;
use crate::spline::{Spline, interpolate};
use arris::geom::{NurbsCurve, Path, PathSegment};
use arris::math::{Axis, Frame, Point3, Vec3};
use std::f64::consts::TAU;

/// Two directions closer than this (radians) count as one straight run: no bend arc.
const STRAIGHT_TURN: f64 = 1e-9;

#[derive(Debug, Clone, PartialEq)]
pub enum PathSpec {
    /// Straight runs between points; each inner corner rounded to radius `bend` (0: sharp).
    Points { points: Vec<[f64; 3]>, bend: f64 },
    /// One C2 curve through every point.
    Smooth { points: Vec<[f64; 3]> },
    /// About the Z axis from (radius, 0, 0), rising `pitch` per turn.
    Helix { radius: f64, pitch: f64, turns: f64 },
}

fn point([x, y, z]: [f64; 3]) -> Point3 {
    Point3::new(x, y, z)
}

fn invalid(parameter: &'static str, value: String, expected: &'static str) -> BrepError {
    BrepError::InvalidParameter { operation: "sweep", parameter, value, expected }
}

impl PathSpec {
    pub(crate) fn to_path(&self) -> Result<Path, BrepError> {
        match self {
            PathSpec::Points { points, bend } => bent(points, *bend),
            PathSpec::Smooth { points } => {
                let Spline { degree, knots, control } =
                    interpolate(points).map_err(|reason| invalid("path", reason, "distinct points"))?;
                let count = control.len();
                let curve = NurbsCurve::new(degree, knots, control.into_iter().map(point).collect(), vec![1.0; count])
                    .map_err(|error| BrepError::kernel("sweep", error))?;
                Ok(Path { start: point(points[0]), segments: vec![PathSegment::Nurbs(curve)] })
            }
            PathSpec::Helix { radius, pitch, turns } => {
                for (parameter, value) in [("radius", radius), ("pitch", pitch), ("turns", turns)] {
                    if !(value.is_finite() && *value > 0.0) {
                        return Err(invalid(parameter, value.to_string(), "a positive number"));
                    }
                }
                let helix =
                    PathSegment::Helix { axis: Axis::z_at(Point3::origin()), pitch: *pitch, angle: turns * TAU };
                Ok(Path { start: Point3::new(*radius, 0.0, 0.0), segments: vec![helix] })
            }
        }
    }

    /// Where the profile is drawn: at the path's start, square to it. For a helix it is the
    /// meridian plane (u radial, v along the axis), as a thread's profile is; otherwise u runs
    /// level across the path and v up, so a profile drawn upright stays upright.
    pub(crate) fn start_frame(&self) -> Result<Frame, BrepError> {
        let (origin, tangent) = match self {
            PathSpec::Helix { radius, .. } => {
                return Frame::new(Point3::new(*radius, 0.0, 0.0), Vec3::new(0.0, -1.0, 0.0), Vec3::x())
                    .map_err(|error| BrepError::kernel("sweep", error));
            }
            PathSpec::Points { points, .. } | PathSpec::Smooth { points } => {
                let [first, second] = [points.first(), points.get(1)];
                let (Some(first), Some(second)) = (first, second) else {
                    return Err(invalid("path", format!("{} points", points.len()), "at least 2 points"));
                };
                let tangent = match self {
                    PathSpec::Smooth { points } => smooth_start_tangent(points)?,
                    _ => point(*second) - point(*first),
                };
                (point(*first), tangent)
            }
        };
        let tangent = tangent
            .try_normalize(f64::EPSILON)
            .ok_or_else(|| invalid("path", "a zero-length start".into(), "distinct points"))?;
        let level = Vec3::z().cross(&tangent);
        let across = if level.norm() < 1e-9 { Vec3::x() } else { level.normalize() };
        Frame::new(origin, tangent, across).map_err(|error| BrepError::kernel("sweep", error))
    }
}

fn smooth_start_tangent(points: &[[f64; 3]]) -> Result<Vec3, BrepError> {
    let Spline { control, .. } = interpolate(points).map_err(|reason| invalid("path", reason, "distinct points"))?;
    // A clamped spline leaves its first point along its first control leg.
    Ok(point(control[1]) - point(control[0]))
}

/// Lines between the points with every inner corner replaced by a tangent arc of `bend`.
fn bent(points: &[[f64; 3]], bend: f64) -> Result<Path, BrepError> {
    if points.len() < 2 {
        return Err(invalid("path", format!("{} points", points.len()), "at least 2 points"));
    }
    if !(bend.is_finite() && bend >= 0.0) {
        return Err(invalid("bend", bend.to_string(), "a radius >= 0"));
    }
    let at: Vec<Point3> = points.iter().copied().map(point).collect();
    let mut segments = Vec::new();
    let mut reach_before = 0.0;
    for corner in 1..at.len() - 1 {
        let incoming = (at[corner] - at[corner - 1]).normalize();
        let outgoing = (at[corner + 1] - at[corner]).normalize();
        let turn = incoming.dot(&outgoing).clamp(-1.0, 1.0).acos();
        if bend == 0.0 || turn < STRAIGHT_TURN {
            segments.push(PathSegment::LineTo(at[corner]));
            reach_before = 0.0;
            continue;
        }
        let reach = bend * (turn / 2.0).tan();
        let room = (at[corner] - at[corner - 1]).norm();
        if reach + reach_before > room + 1e-9 || reach > (at[corner + 1] - at[corner]).norm() + 1e-9 {
            return Err(invalid(
                "bend",
                format!("{bend} at point {corner}"),
                "a radius whose arc fits both neighbouring runs",
            ));
        }
        let entry = at[corner] - incoming * reach;
        let exit = at[corner] + outgoing * reach;
        let inward = (outgoing - incoming).normalize();
        let center = at[corner] + inward * (bend / (turn / 2.0).cos());
        let via = center - inward * bend;
        segments.push(PathSegment::LineTo(entry));
        segments.push(PathSegment::ArcTo { via, to: exit });
        reach_before = reach;
    }
    segments.push(PathSegment::LineTo(at[at.len() - 1]));
    Ok(Path { start: at[0], segments })
}
