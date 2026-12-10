//! Sweeps of a profile along a path and lofts through stacked sections. Faces are named
//! `start`, `end` and `side` (sweep) or `bottom`, `top` and `side` (loft).

use crate::error::BrepError;
use crate::label::{FaceLabel, Naming};
use crate::path::PathSpec;
use crate::sketch::{plane, polygon_loop};
use crate::workshop::{BrepShape, UNLIMITED, Workshop};
use arris::geom::{FrameLaw, Profile, ProfileLoop};
use arris::math::{Frame, Point2, Vec3};
use arris::ops::{LoftKind, loft, sweep};
use arris::topo::provenance::{PathPart, Role, SweepPart};

/// A closed 2D outline: a polygon or a circle.
#[derive(Debug, Clone, PartialEq)]
pub enum Outline {
    Polygon(Vec<[f64; 2]>),
    Circle { center: [f64; 2], radius: f64 },
}

/// A loft section: an outline in the horizontal plane at height `z`.
#[derive(Debug, Clone, PartialEq)]
pub struct Section {
    pub z: f64,
    pub outline: Outline,
}

impl Outline {
    fn to_loop(&self, operation: &'static str) -> Result<ProfileLoop, BrepError> {
        match self {
            Outline::Polygon(points) => polygon_loop(operation, points),
            Outline::Circle { center, radius } => {
                if !(radius.is_finite() && *radius > 0.0) {
                    return Err(BrepError::InvalidParameter {
                        operation,
                        parameter: "radius",
                        value: radius.to_string(),
                        expected: "a positive number",
                    });
                }
                Ok(ProfileLoop::Circle { center: Point2::new(center[0], center[1]), radius: *radius })
            }
        }
    }

    fn on(&self, operation: &'static str, frame: Frame) -> Result<Profile, BrepError> {
        Ok(Profile { plane: frame, outer: self.to_loop(operation)?, holes: Vec::new() })
    }
}

impl Workshop {
    pub fn swept(&mut self, name: &str, outline: &Outline, path: &PathSpec) -> Result<BrepShape, BrepError> {
        let profile = outline.on("sweep", path.start_frame()?)?;
        let law = match path {
            PathSpec::Helix { .. } => FrameLaw::FixedBinormal(Vec3::z_axis()),
            _ => FrameLaw::RotationMinimizing,
        };
        let result = sweep(&mut self.model, &profile, &path.to_path()?, law, &UNLIMITED);
        let role = |role: Role| match role {
            Role::Sweep(PathPart { part, .. }) => {
                sweep_face(part, "start", "end").map(|role| FaceLabel::new(name, role))
            }
            _ => None,
        };
        self.finish("sweep", result, &[], &Naming { role: &role, ..Naming::plain() })
    }

    /// A solid through `sections` from bottom to top: ruled (straight between sections) or smooth.
    pub fn lofted(&mut self, name: &str, sections: &[Section], smooth: bool) -> Result<BrepShape, BrepError> {
        if sections.len() < 2 {
            return Err(BrepError::InvalidParameter {
                operation: "loft",
                parameter: "sections",
                value: sections.len().to_string(),
                expected: "at least 2 sections",
            });
        }
        if let Some(pair) = sections.windows(2).position(|pair| pair[1].z <= pair[0].z) {
            return Err(BrepError::InvalidParameter {
                operation: "loft",
                parameter: "z",
                value: format!("section {} at {} after {}", pair + 1, sections[pair + 1].z, sections[pair].z),
                expected: "heights rising from one section to the next",
            });
        }
        let profiles: Vec<Profile> = sections
            .iter()
            .map(|section| section.outline.on("loft", plane::horizontal(section.z)))
            .collect::<Result<_, _>>()?;
        let kind = if smooth { LoftKind::Smooth } else { LoftKind::Ruled };
        let result = loft(&mut self.model, &profiles, kind, false, &UNLIMITED);
        let role = |role: Role| match role {
            Role::Loft(PathPart { part, .. }) => {
                sweep_face(part, "bottom", "top").map(|role| FaceLabel::new(name, role))
            }
            _ => None,
        };
        self.finish("loft", result, &[], &Naming { role: &role, ..Naming::plain() })
    }
}

fn sweep_face(part: SweepPart, start: &'static str, end: &'static str) -> Option<&'static str> {
    match part {
        SweepPart::StartCap => Some(start),
        SweepPart::EndCap => Some(end),
        SweepPart::Side { .. } => Some("side"),
        _ => None,
    }
}
