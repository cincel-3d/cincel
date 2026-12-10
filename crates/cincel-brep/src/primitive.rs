//! Exact primitives with the same placement and face names as the mesh kernel's: centred on the
//! origin, `left/right/front/back/bottom/top` on a box, `bottom/top/wall` on a cylinder.

use crate::error::{BrepError, require_positive};
use crate::label::{FaceLabel, Naming};
use crate::sketch::{plane, polygon_loop};
use crate::workshop::{BrepShape, UNLIMITED, Workshop};
use arris::geom::{Profile, ProfileLoop, ProfileSegment};
use arris::math::{Axis, Point2, Point3, Vec3};
use arris::ops::{extrude, primitive_box, primitive_cylinder, revolve};
use arris::topo::provenance::{BoxPart, Coord, CylinderPart, Role, Side, SweepPart};
use std::f64::consts::TAU;

/// Which world axis a cylinder runs along.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CylinderAxis {
    X,
    Y,
    Z,
}

impl Workshop {
    pub fn cuboid(&mut self, name: &str, size: [f64; 3]) -> Result<BrepShape, BrepError> {
        for (parameter, value) in ["width", "depth", "height"].into_iter().zip(size) {
            require_positive("box", parameter, value)?;
        }
        let low = Point3::new(-size[0] / 2.0, -size[1] / 2.0, -size[2] / 2.0);
        let result = primitive_box(&mut self.model, low, -low, &UNLIMITED);
        let role = |role: Role| match role {
            Role::Box(BoxPart::Face(coord, side)) => Some(FaceLabel::new(name, box_face(coord, side))),
            _ => None,
        };
        self.finish("box", result, &[], &Naming { role: &role, ..Naming::plain() })
    }

    /// A cylinder, or a cone or frustum when the radii differ, centred on the origin.
    pub fn cylinder(
        &mut self,
        name: &str,
        radius_bottom: f64,
        radius_top: f64,
        height: f64,
        axis: CylinderAxis,
    ) -> Result<BrepShape, BrepError> {
        require_positive("cylinder", "height", height)?;
        require_positive("cylinder", "radius", radius_bottom.max(radius_top))?;
        if radius_bottom < 0.0 || radius_top < 0.0 {
            return Err(BrepError::InvalidParameter {
                operation: "cylinder",
                parameter: "radius",
                value: format!("{radius_bottom} / {radius_top}"),
                expected: "radii >= 0",
            });
        }
        let direction = match axis {
            CylinderAxis::X => Vec3::x(),
            CylinderAxis::Y => Vec3::y(),
            CylinderAxis::Z => Vec3::z(),
        };
        if radius_bottom == radius_top {
            let base = Axis::new(Point3::origin() - direction * (height / 2.0), direction)
                .map_err(|error| BrepError::kernel("cylinder", error))?;
            let result = primitive_cylinder(&mut self.model, base, radius_bottom, height, &UNLIMITED);
            let role = |role: Role| match role {
                Role::Cylinder(part) => cylinder_face(part).map(|role| FaceLabel::new(name, role)),
                _ => None,
            };
            return self.finish("cylinder", result, &[], &Naming { role: &role, ..Naming::plain() });
        }
        let half = height / 2.0;
        let mut outline = vec![[0.0, -half], [radius_bottom, -half], [radius_top, half]];
        if radius_top > 0.0 {
            outline.push([0.0, half]);
        }
        let cone = self.revolved(name, "cone", &outline, 360.0, &|segment| {
            Some(["bottom", "wall"].get(segment).unwrap_or(&"top").to_string())
        })?;
        self.turned_to(cone, axis)
    }

    pub fn sphere(&mut self, name: &str, radius: f64) -> Result<BrepShape, BrepError> {
        require_positive("sphere", "radius", radius)?;
        let half_disc = ProfileLoop::Path {
            start: Point2::new(0.0, -radius),
            segments: vec![
                ProfileSegment::ArcTo { via: Point2::new(radius, 0.0), to: Point2::new(0.0, radius) },
                ProfileSegment::LineTo(Point2::new(0.0, -radius)),
            ],
        };
        let profile = Profile { plane: plane::meridian(), outer: half_disc, holes: Vec::new() };
        let result = revolve(&mut self.model, &profile, Axis::z_at(Point3::origin()), TAU, &UNLIMITED);
        let role = |role: Role| match role {
            Role::Revolve(SweepPart::Side { .. }) => Some(FaceLabel::new(name, "surface")),
            _ => None,
        };
        self.finish("sphere", result, &[], &Naming { role: &role, ..Naming::plain() })
    }

    /// A counter-clockwise XY outline with holes, spanning z from -height/2 to height/2.
    pub fn extrusion(
        &mut self,
        name: &str,
        outline: &[[f64; 2]],
        holes: &[Vec<[f64; 2]>],
        height: f64,
    ) -> Result<BrepShape, BrepError> {
        require_positive("extrude", "height", height)?;
        let profile = Profile {
            plane: plane::horizontal(-height / 2.0),
            outer: polygon_loop("extrude", outline)?,
            holes: holes.iter().map(|hole| polygon_loop("extrude", hole)).collect::<Result<_, _>>()?,
        };
        let result = extrude(&mut self.model, &profile, Vec3::z(), height, &UNLIMITED);
        let role = |role: Role| match role {
            Role::Extrude(SweepPart::StartCap) => Some(FaceLabel::new(name, "bottom")),
            Role::Extrude(SweepPart::EndCap) => Some(FaceLabel::new(name, "top")),
            Role::Extrude(SweepPart::Side { .. }) => Some(FaceLabel::new(name, "side")),
            _ => None,
        };
        self.finish("extrude", result, &[], &Naming { role: &role, ..Naming::plain() })
    }

    /// A (radius, z) profile turned about Z; its faces are named `segment<i>` after the profile
    /// segment that sweeps them, like the mesh kernel's.
    pub fn revolution(&mut self, name: &str, profile: &[[f64; 2]], degrees: f64) -> Result<BrepShape, BrepError> {
        require_positive("revolve", "degrees", degrees)?;
        let segments = profile.len();
        self.revolved(name, "revolve", profile, degrees.min(360.0), &|segment| {
            (segment < segments).then(|| format!("segment{segment}"))
        })
    }

    fn revolved(
        &mut self,
        name: &str,
        operation: &'static str,
        outline: &[[f64; 2]],
        degrees: f64,
        segment_role: &dyn Fn(usize) -> Option<String>,
    ) -> Result<BrepShape, BrepError> {
        let profile = Profile { plane: plane::meridian(), outer: polygon_loop(operation, outline)?, holes: Vec::new() };
        let result = revolve(&mut self.model, &profile, Axis::z_at(Point3::origin()), degrees.to_radians(), &UNLIMITED);
        let role = |role: Role| match role {
            Role::Revolve(SweepPart::Side { segment, .. }) => {
                segment_role(segment).map(|role| FaceLabel::new(name, &role))
            }
            Role::Revolve(SweepPart::StartCap) => Some(FaceLabel::new(name, "start")),
            Role::Revolve(SweepPart::EndCap) => Some(FaceLabel::new(name, "end")),
            _ => None,
        };
        self.finish(operation, result, &[], &Naming { role: &role, ..Naming::plain() })
    }

    /// A Z-built shape laid along X or Y the way the mesh kernel lays its cylinders.
    fn turned_to(&mut self, shape: BrepShape, axis: CylinderAxis) -> Result<BrepShape, BrepError> {
        match axis {
            CylinderAxis::Z => Ok(shape),
            CylinderAxis::X => self.rotated(&shape, [0.0, 90.0, 0.0], [0.0; 3]),
            CylinderAxis::Y => self.rotated(&shape, [-90.0, 0.0, 0.0], [0.0; 3]),
        }
    }
}

fn box_face(coord: Coord, side: Side) -> &'static str {
    match (coord, side) {
        (Coord::X, Side::Min) => "left",
        (Coord::X, Side::Max) => "right",
        (Coord::Y, Side::Min) => "front",
        (Coord::Y, Side::Max) => "back",
        (Coord::Z, Side::Min) => "bottom",
        (Coord::Z, Side::Max) => "top",
    }
}

fn cylinder_face(part: CylinderPart) -> Option<&'static str> {
    match part {
        CylinderPart::Wall => Some("wall"),
        CylinderPart::BottomCap => Some("bottom"),
        CylinderPart::TopCap => Some("top"),
        _ => None,
    }
}
