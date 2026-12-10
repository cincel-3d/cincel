//! Primitive, boolean and contact cases built with arris.

use super::convert::{UNLIMITED, box_between, cylinder, rigid_motion, through_z, turn_about_z};
use crate::brep::cases::CaseId;
use crate::brep::kernel::Failure;
use crate::brep::spec::*;
use arris::ops::{common, cut, cut_many, fuse, transform};
use arris::topo::{Body, Model};
use std::f64::consts::FRAC_PI_4;

const UP: [f64; 3] = [0.0, 0.0, 1.0];
const ALONG_X: [f64; 3] = [1.0, 0.0, 0.0];

pub fn plate(model: &mut Model) -> Result<Body, Failure> {
    box_between(model, [0.0; 3], PLATE_MAX)
}

pub fn through_hole_plate(model: &mut Model) -> Result<Body, Failure> {
    let plate = plate(model)?;
    let hole = through_z(model, PLATE_CENTER, HOLE_RADIUS, 0.0, PLATE_MAX[2])?;
    Ok(cut(model, plate, hole, &UNLIMITED)?.0)
}

pub fn build(model: &mut Model, case: CaseId) -> Result<Body, Failure> {
    let [center_x, center_y] = PLATE_CENTER;
    match case {
        CaseId::Box => plate(model),
        CaseId::Cylinder => cylinder(model, [0.0; 3], UP, CYLINDER_RADIUS, CYLINDER_HEIGHT),
        CaseId::ThroughHole => through_hole_plate(model),
        CaseId::BlindHole => {
            let plate = plate(model)?;
            let floor = PLATE_MAX[2] - BLIND_HOLE_DEPTH;
            let hole = cylinder(model, [center_x, center_y, floor], UP, HOLE_RADIUS, BLIND_HOLE_DEPTH + OVERSHOOT)?;
            Ok(cut(model, plate, hole, &UNLIMITED)?.0)
        }
        CaseId::BoltPattern => bolt_pattern(model),
        CaseId::BossFuse => {
            let plate = plate(model)?;
            let boss = cylinder(model, [center_x, center_y, BOSS_BASE_Z], UP, BOSS_RADIUS, BOSS_TOP_Z - BOSS_BASE_Z)?;
            Ok(fuse(model, plate, boss, &UNLIMITED)?.0)
        }
        CaseId::Common => {
            let half = COMMON_BOX_HALF;
            let block = box_between(model, [-half, -half, 0.0], [half, half, COMMON_BOX_HEIGHT])?;
            let round = through_z(model, [0.0, 0.0], COMMON_CYLINDER_RADIUS, 0.0, COMMON_BOX_HEIGHT)?;
            Ok(common(model, block, round, &UNLIMITED)?.0)
        }
        CaseId::CrossCylinderCut => {
            let main = main_pipe(model, PIPE_OUTER_RADIUS, 0.0)?;
            let base = [0.0, 0.0, -CROSS_CUTTER_HALF_LENGTH];
            let cutter = cylinder(model, base, UP, BRANCH_OUTER_RADIUS, 2.0 * CROSS_CUTTER_HALF_LENGTH)?;
            Ok(cut(model, main, cutter, &UNLIMITED)?.0)
        }
        CaseId::PipeTee => pipe_tee(model),
        other => contact(model, other),
    }
}

fn bolt_pattern(model: &mut Model) -> Result<Body, Failure> {
    let plate = box_between(model, [0.0; 3], PATTERN_PLATE_MAX)?;
    let mut holes = Vec::new();
    for x in PATTERN_COORDINATES {
        for y in PATTERN_COORDINATES {
            holes.push(through_z(model, [x, y], PATTERN_HOLE_RADIUS, 0.0, PATTERN_PLATE_MAX[2])?);
        }
    }
    Ok(cut_many(model, plate, &holes, &UNLIMITED)?.0)
}

/// The main run along x over [-L/2, L/2], longer by `extra` at each end.
fn main_pipe(model: &mut Model, radius: f64, extra: f64) -> Result<Body, Failure> {
    let start = [-PIPE_LENGTH / 2.0 - extra, 0.0, 0.0];
    cylinder(model, start, ALONG_X, radius, PIPE_LENGTH + 2.0 * extra)
}

fn pipe_tee(model: &mut Model) -> Result<Body, Failure> {
    let main = main_pipe(model, PIPE_OUTER_RADIUS, 0.0)?;
    let branch = cylinder(model, [0.0; 3], UP, BRANCH_OUTER_RADIUS, BRANCH_HEIGHT)?;
    let solid = fuse(model, main, branch, &UNLIMITED)?.0;
    let main_bore = main_pipe(model, PIPE_INNER_RADIUS, OVERSHOOT)?;
    let branch_bore = cylinder(model, [0.0; 3], UP, BRANCH_INNER_RADIUS, BRANCH_HEIGHT + OVERSHOOT)?;
    Ok(cut_many(model, solid, &[main_bore, branch_bore], &UNLIMITED)?.0)
}

fn contact(model: &mut Model, case: CaseId) -> Result<Body, Failure> {
    let cube = [CONTACT_CUBE_SIZE; 3];
    match case {
        CaseId::RotatedCut => rotated_cut(model),
        CaseId::TurnedSquareFuse => {
            let half = TURNED_SQUARE_HALF;
            let (min, max) = ([-half, -half, 0.0], [half, half, TURNED_SQUARE_HEIGHT]);
            let first = box_between(model, min, max)?;
            let second = box_between(model, min, max)?;
            let turned = transform(model, second, &turn_about_z(FRAC_PI_4), &UNLIMITED)?.0;
            Ok(fuse(model, first, turned, &UNLIMITED)?.0)
        }
        CaseId::CoplanarFuse => fused_boxes(model, [[0.0; 3], cube], COPLANAR_SECOND_BOX),
        CaseId::EdgeTouchFuse => fused_boxes(model, [[0.0; 3], cube], EDGE_TOUCH_SECOND_BOX),
        CaseId::TangentCylinderFuse => {
            let plate = plate(model)?;
            let axis_height = PLATE_MAX[2] + TANGENT_CYLINDER_RADIUS;
            let start = [0.0, PLATE_CENTER[1], axis_height];
            let roller = cylinder(model, start, ALONG_X, TANGENT_CYLINDER_RADIUS, PLATE_MAX[0])?;
            Ok(fuse(model, plate, roller, &UNLIMITED)?.0)
        }
        CaseId::FlushPocketCut => {
            let plate = plate(model)?;
            let pocket = box_between(model, POCKET_BOX[0], POCKET_BOX[1])?;
            Ok(cut(model, plate, pocket, &UNLIMITED)?.0)
        }
        other => Err(Failure::Error(format!("{other:?} no es un caso booleano"))),
    }
}

fn rotated_cut(model: &mut Model) -> Result<Body, Failure> {
    let half = ROTATED_CUBE_HALF;
    let cube = box_between(model, [-half; 3], [half; 3])?;
    let hole = through_z(model, [0.0, 0.0], ROTATED_HOLE_RADIUS, -half, half)?;
    let motion = rigid_motion();
    let cube = transform(model, cube, &motion, &UNLIMITED)?.0;
    let hole = transform(model, hole, &motion, &UNLIMITED)?.0;
    Ok(cut(model, cube, hole, &UNLIMITED)?.0)
}

fn fused_boxes(model: &mut Model, first: [[f64; 3]; 2], second: [[f64; 3]; 2]) -> Result<Body, Failure> {
    let first = box_between(model, first[0], first[1])?;
    let second = box_between(model, second[0], second[1])?;
    Ok(fuse(model, first, second, &UNLIMITED)?.0)
}
