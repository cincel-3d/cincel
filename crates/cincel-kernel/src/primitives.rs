//! Primitive solids, centered on the origin, with named faces (`top`, `wall`, `left`…).
//! Shapes come from manifold's constructors; this module only decides each triangle's face role.

use crate::error::{KernelError, require_positive};
use crate::labels::FaceRole;
use crate::resolution::Resolution;
use crate::solid::{Solid, require_ok};
use crate::transform::rotate_degrees;
use manifold_rust::linalg::{Vec2, Vec3};
use manifold_rust::manifold::Manifold;

mod classify;

use classify::{TriangleSample, samples_of};

/// A normal this close to an axis counts as facing along it (cos of about 2.5°).
const AXIS_ALIGNED_COSINE: f64 = 0.999;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Axis {
    X,
    Y,
    #[default]
    Z,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BoxSpec {
    /// Width (X), depth (Y), height (Z).
    pub size: [f64; 3],
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CylinderSpec {
    pub radius_bottom: f64,
    /// Zero makes a cone.
    pub radius_top: f64,
    pub height: f64,
    pub axis: Axis,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SphereSpec {
    pub radius: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ExtrudeSpec {
    /// Counter-clockwise outline in the XY plane; holes are clockwise loops inside it.
    pub outline: Vec<[f64; 2]>,
    pub holes: Vec<Vec<[f64; 2]>>,
    pub height: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct RevolveSpec {
    /// Open or closed polyline of (radius, height) points, revolved around Z.
    pub profile: Vec<[f64; 2]>,
    pub degrees: f64,
}

fn role(name: &str, smooth: bool) -> FaceRole {
    FaceRole { role: name.to_string(), smooth }
}

impl BoxSpec {
    pub fn build(&self, name: &str) -> Result<Solid, KernelError> {
        for (parameter, value) in ["width", "depth", "height"].into_iter().zip(self.size) {
            require_positive("box", parameter, value)?;
        }
        let manifold = Manifold::cube(Vec3::new(self.size[0], self.size[1], self.size[2]), true);
        let roles = ["left", "right", "front", "back", "bottom", "top"].map(|name| role(name, false));
        // Face order matches `roles`: -X, +X, -Y, +Y, -Z, +Z.
        labeled("box", name, &manifold, &roles, |sample| {
            let axis = (0..3).max_by(|&a, &b| sample.normal[a].abs().total_cmp(&sample.normal[b].abs())).unwrap_or(2);
            (axis * 2 + usize::from(sample.normal[axis] > 0.0)) as u32
        })
    }
}

impl CylinderSpec {
    pub fn build(&self, name: &str, resolution: &Resolution) -> Result<Solid, KernelError> {
        require_positive("cylinder", "radius", self.radius_bottom.max(self.radius_top))?;
        require_positive("cylinder", "height", self.height)?;
        if self.radius_bottom < 0.0 || self.radius_top < 0.0 {
            return Err(KernelError::InvalidParameter {
                operation: "cylinder",
                parameter: "radius",
                value: format!("{} / {}", self.radius_bottom, self.radius_top),
                expected: "radii >= 0",
            });
        }
        let segments = resolution.segments_for_radius(self.radius_bottom.max(self.radius_top));
        let manifold =
            Manifold::cylinder_centered(self.height, self.radius_bottom, self.radius_top, segments as i32, true);
        let roles = [role("bottom", false), role("top", false), role("wall", true)];
        let along_z = labeled("cylinder", name, &manifold, &roles, |sample| {
            if sample.normal[2] <= -AXIS_ALIGNED_COSINE {
                0
            } else if sample.normal[2] >= AXIS_ALIGNED_COSINE {
                1
            } else {
                2
            }
        })?;
        Ok(match self.axis {
            Axis::Z => along_z,
            Axis::X => rotate_degrees(&along_z, [0.0, 90.0, 0.0]),
            Axis::Y => rotate_degrees(&along_z, [-90.0, 0.0, 0.0]),
        })
    }
}

impl SphereSpec {
    pub fn build(&self, name: &str, resolution: &Resolution) -> Result<Solid, KernelError> {
        require_positive("sphere", "radius", self.radius)?;
        let manifold = Manifold::sphere(self.radius, resolution.segments_for_radius(self.radius) as i32);
        labeled("sphere", name, &manifold, &[role("surface", true)], |_| 0)
    }
}

impl ExtrudeSpec {
    pub fn build(&self, name: &str) -> Result<Solid, KernelError> {
        require_positive("extrude", "height", self.height)?;
        require_polygon("extrude", "outline", &self.outline)?;
        let mut loops = vec![to_polygon(&self.outline)];
        loops.extend(self.holes.iter().map(|hole| to_polygon(hole)));
        let manifold = Manifold::extrude(&loops, self.height, 0, 0.0, Vec2::new(1.0, 1.0)).translate(Vec3::new(
            0.0,
            0.0,
            -self.height / 2.0,
        ));
        let roles = [role("bottom", false), role("top", false), role("side", false)];
        labeled("extrude", name, &manifold, &roles, |sample| {
            if sample.normal[2] <= -AXIS_ALIGNED_COSINE {
                0
            } else if sample.normal[2] >= AXIS_ALIGNED_COSINE {
                1
            } else {
                2
            }
        })
    }
}

impl RevolveSpec {
    pub fn build(&self, name: &str, resolution: &Resolution) -> Result<Solid, KernelError> {
        require_polygon("revolve", "profile", &self.profile)?;
        require_positive("revolve", "degrees", self.degrees)?;
        let largest_radius = self.profile.iter().map(|point| point[0]).fold(0.0, f64::max);
        let segments = resolution.segments_for_radius(require_positive("revolve", "max radius", largest_radius)?);
        let manifold = Manifold::revolve(&vec![to_polygon(&self.profile)], segments as i32, self.degrees);
        let segment_count = self.profile.len();
        let roles: Vec<FaceRole> = (0..segment_count)
            .map(|index| {
                let (start, end) = (self.profile[index], self.profile[(index + 1) % segment_count]);
                // A horizontal profile segment sweeps a flat disc; every other one sweeps a curved surface.
                role(&format!("segment{index}"), (start[1] - end[1]).abs() > f64::EPSILON)
            })
            .collect();
        let profile = self.profile.clone();
        labeled("revolve", name, &manifold, &roles, move |sample| nearest_profile_segment(&profile, sample))
    }
}

fn labeled(
    operation: &'static str,
    name: &str,
    manifold: &Manifold,
    roles: &[FaceRole],
    classify: impl Fn(&TriangleSample) -> u32,
) -> Result<Solid, KernelError> {
    require_ok(operation, manifold)?;
    let (positions, triangles, samples) = samples_of(manifold);
    let face_ids = samples.iter().map(classify).collect();
    Solid::from_faces(operation, name, &positions, &triangles, face_ids, roles)
}

fn nearest_profile_segment(profile: &[[f64; 2]], sample: &TriangleSample) -> u32 {
    let point = [sample.centroid[0].hypot(sample.centroid[1]), sample.centroid[2]];
    (0..profile.len())
        .min_by(|&a, &b| {
            let distance =
                |index: usize| distance_to_segment(point, profile[index], profile[(index + 1) % profile.len()]);
            distance(a).total_cmp(&distance(b))
        })
        .unwrap_or(0) as u32
}

fn distance_to_segment(point: [f64; 2], start: [f64; 2], end: [f64; 2]) -> f64 {
    let along = [end[0] - start[0], end[1] - start[1]];
    let length_squared = along[0] * along[0] + along[1] * along[1];
    let fraction = if length_squared == 0.0 {
        0.0
    } else {
        (((point[0] - start[0]) * along[0] + (point[1] - start[1]) * along[1]) / length_squared).clamp(0.0, 1.0)
    };
    let closest = [start[0] + fraction * along[0], start[1] + fraction * along[1]];
    (point[0] - closest[0]).hypot(point[1] - closest[1])
}

fn to_polygon(points: &[[f64; 2]]) -> Vec<Vec2> {
    points.iter().map(|point| Vec2::new(point[0], point[1])).collect()
}

const MIN_POLYGON_POINTS: usize = 3;

fn require_polygon(operation: &'static str, parameter: &'static str, points: &[[f64; 2]]) -> Result<(), KernelError> {
    if points.len() >= MIN_POLYGON_POINTS && points.iter().flatten().all(|value| value.is_finite()) {
        return Ok(());
    }
    Err(KernelError::InvalidParameter {
        operation,
        parameter,
        value: format!("{} points", points.len()),
        expected: "at least 3 finite points",
    })
}
