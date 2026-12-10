//! The primitive, boolean and contact cases built with monstertruck.

use super::booleans::{common, cut, cut_all, fuse};
use super::shapes::{box_solid, cylinder, moved, rigid_motion, through_hole_plate};
use crate::brep::cases::CaseId;
use crate::brep::kernel::Failure;
use crate::brep::spec::*;
use monstertruck::modeling::{Point3, Rad, Solid, Vector3, builder};
use std::f64::consts::FRAC_PI_4;

const UP: [f64; 3] = [0.0, 0.0, 1.0];
const ALONG_X: [f64; 3] = [1.0, 0.0, 0.0];

pub fn build(case: CaseId) -> Result<Solid, Failure> {
    let plate = || box_solid([0.0; 3], PLATE_MAX);
    let [center_x, center_y] = PLATE_CENTER;
    match case {
        CaseId::Box => Ok(plate()),
        CaseId::Cylinder => cylinder([0.0; 3], UP, CYLINDER_RADIUS, CYLINDER_HEIGHT),
        CaseId::ThroughHole => through_hole_plate(),
        CaseId::BlindHole => {
            let depth = PLATE_MAX[2] - BLIND_HOLE_DEPTH;
            let hole = cylinder([center_x, center_y, depth], UP, HOLE_RADIUS, BLIND_HOLE_DEPTH + OVERSHOOT)?;
            cut(&plate(), &hole)
        }
        CaseId::BoltPattern => bolt_pattern(),
        CaseId::BossFuse => {
            let boss = cylinder([center_x, center_y, BOSS_BASE_Z], UP, BOSS_RADIUS, BOSS_TOP_Z - BOSS_BASE_Z)?;
            fuse(&plate(), &boss)
        }
        CaseId::Common => {
            let block = box_solid(
                [-COMMON_BOX_HALF, -COMMON_BOX_HALF, 0.0],
                [COMMON_BOX_HALF, COMMON_BOX_HALF, COMMON_BOX_HEIGHT],
            );
            let height = COMMON_BOX_HEIGHT + 2.0 * OVERSHOOT;
            common(&block, &cylinder([0.0, 0.0, -OVERSHOOT], UP, COMMON_CYLINDER_RADIUS, height)?)
        }
        CaseId::CrossCylinderCut => {
            let cutter_base = [0.0, 0.0, -CROSS_CUTTER_HALF_LENGTH];
            let cutter = cylinder(cutter_base, UP, BRANCH_OUTER_RADIUS, 2.0 * CROSS_CUTTER_HALF_LENGTH)?;
            cut(&main_pipe(PIPE_OUTER_RADIUS, 0.0)?, &cutter)
        }
        CaseId::PipeTee => pipe_tee(),
        _ => contact_case(case),
    }
}

fn bolt_pattern() -> Result<Solid, Failure> {
    let height = PATTERN_PLATE_MAX[2] + 2.0 * OVERSHOOT;
    let mut holes = Vec::new();
    for x in PATTERN_COORDINATES {
        for y in PATTERN_COORDINATES {
            holes.push(cylinder([x, y, -OVERSHOOT], UP, PATTERN_HOLE_RADIUS, height)?);
        }
    }
    cut_all(box_solid([0.0; 3], PATTERN_PLATE_MAX), &holes)
}

/// The main run along x, lengthened by `overshoot` at both ends.
fn main_pipe(radius: f64, overshoot: f64) -> Result<Solid, Failure> {
    let half = PIPE_LENGTH / 2.0 + overshoot;
    cylinder([-half, 0.0, 0.0], ALONG_X, radius, 2.0 * half)
}

fn pipe_tee() -> Result<Solid, Failure> {
    let branch = cylinder([0.0; 3], UP, BRANCH_OUTER_RADIUS, BRANCH_HEIGHT)?;
    let outer = fuse(&main_pipe(PIPE_OUTER_RADIUS, 0.0)?, &branch)?;
    let branch_bore = cylinder([0.0; 3], UP, BRANCH_INNER_RADIUS, BRANCH_HEIGHT + OVERSHOOT)?;
    cut_all(outer, &[main_pipe(PIPE_INNER_RADIUS, OVERSHOOT)?, branch_bore])
}

fn contact_case(case: CaseId) -> Result<Solid, Failure> {
    let contact_cube = || box_solid([0.0; 3], [CONTACT_CUBE_SIZE; 3]);
    let plate = || box_solid([0.0; 3], PLATE_MAX);
    match case {
        CaseId::RotatedCut => {
            let half = ROTATED_CUBE_HALF;
            let cube = box_solid([-half; 3], [half; 3]);
            let hole = cylinder([0.0, 0.0, -half - OVERSHOOT], UP, ROTATED_HOLE_RADIUS, 2.0 * (half + OVERSHOOT))?;
            cut(&moved(&cube, rigid_motion()), &moved(&hole, rigid_motion()))
        }
        CaseId::TurnedSquareFuse => {
            let half = TURNED_SQUARE_HALF;
            let square = box_solid([-half, -half, 0.0], [half, half, TURNED_SQUARE_HEIGHT]);
            let turned = builder::rotated(&square, Point3::new(0.0, 0.0, 0.0), Vector3::unit_z(), Rad(FRAC_PI_4));
            fuse(&square, &turned)
        }
        CaseId::CoplanarFuse => fuse(&contact_cube(), &box_solid(COPLANAR_SECOND_BOX[0], COPLANAR_SECOND_BOX[1])),
        CaseId::EdgeTouchFuse => fuse(&contact_cube(), &box_solid(EDGE_TOUCH_SECOND_BOX[0], EDGE_TOUCH_SECOND_BOX[1])),
        CaseId::TangentCylinderFuse => {
            let axis_height = PLATE_MAX[2] + TANGENT_CYLINDER_RADIUS;
            let rod = cylinder([0.0, PLATE_CENTER[1], axis_height], ALONG_X, TANGENT_CYLINDER_RADIUS, PLATE_MAX[0])?;
            fuse(&plate(), &rod)
        }
        CaseId::FlushPocketCut => cut(&plate(), &box_solid(POCKET_BOX[0], POCKET_BOX[1])),
        other => Err(Failure::Error(format!("caso {other:?} sin ruta en el adaptador de monstertruck"))),
    }
}
