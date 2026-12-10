//! Primitive and boolean cases, and the boolean helpers the other case groups share.

use super::geometry::{cuboid, cylinder, through_cylinder};
use super::{Built, failure};
use crate::brep::cases::CaseId;
use crate::brep::spec::*;
use solidcore::boolean::api_brep::{boolean_difference, boolean_intersection, boolean_lists, boolean_union};
use solidcore::{Brep, Kernel};

/// `boolean_lists` operation code for "A minus B".
const LISTS_DIFFERENCE: i32 = 3;

pub fn build(k: &mut Kernel, case: CaseId) -> Built<Brep> {
    match case {
        CaseId::Box => plate(k),
        CaseId::Cylinder => cylinder(k, [0.0; 3], [0.0, 0.0, 1.0], CYLINDER_RADIUS, CYLINDER_HEIGHT),
        CaseId::ThroughHole => through_hole_plate(k),
        CaseId::BlindHole => {
            let plate = plate(k)?;
            let bottom = PLATE_MAX[2] - BLIND_HOLE_DEPTH;
            let base = [PLATE_CENTER[0], PLATE_CENTER[1], bottom];
            let hole = cylinder(k, base, [0.0, 0.0, 1.0], HOLE_RADIUS, BLIND_HOLE_DEPTH + OVERSHOOT)?;
            cut(k, plate, hole)
        }
        CaseId::BoltPattern => bolt_pattern(k),
        CaseId::BossFuse => {
            let plate = plate(k)?;
            let base = [PLATE_CENTER[0], PLATE_CENTER[1], BOSS_BASE_Z];
            let boss = cylinder(k, base, [0.0, 0.0, 1.0], BOSS_RADIUS, BOSS_TOP_Z - BOSS_BASE_Z)?;
            fuse(k, plate, boss)
        }
        CaseId::Common => {
            let half = COMMON_BOX_HALF;
            let block = cuboid(k, [-half, -half, 0.0], [half, half, COMMON_BOX_HEIGHT])?;
            let disc = through_cylinder(k, [0.0, 0.0], COMMON_CYLINDER_RADIUS, 0.0, COMMON_BOX_HEIGHT)?;
            boolean_intersection(k, block, disc).map_err(failure)
        }
        CaseId::CrossCylinderCut => {
            let main = main_pipe(k, PIPE_OUTER_RADIUS, 0.0)?;
            let base = [0.0, 0.0, -CROSS_CUTTER_HALF_LENGTH];
            let cutter = cylinder(k, base, [0.0, 0.0, 1.0], BRANCH_OUTER_RADIUS, 2.0 * CROSS_CUTTER_HALF_LENGTH)?;
            cut(k, main, cutter)
        }
        _ => pipe_tee(k),
    }
}

pub fn plate(k: &mut Kernel) -> Built<Brep> {
    cuboid(k, [0.0; 3], PLATE_MAX)
}

pub fn through_hole_plate(k: &mut Kernel) -> Built<Brep> {
    let plate = plate(k)?;
    let hole = through_cylinder(k, PLATE_CENTER, HOLE_RADIUS, 0.0, PLATE_MAX[2])?;
    cut(k, plate, hole)
}

pub fn cut(k: &mut Kernel, target: Brep, tool: Brep) -> Built<Brep> {
    boolean_difference(k, target, tool).map_err(failure)
}

pub fn fuse(k: &mut Kernel, a: Brep, b: Brep) -> Built<Brep> {
    boolean_union(k, a, b).map_err(failure)
}

/// `target` minus every tool in one multi-operand boolean (`SmApiBooleanLists`).
pub fn cut_all(k: &mut Kernel, target: Brep, tools: &[Brep]) -> Built<Brep> {
    let mut result = boolean_lists(k, &[target], &[], tools, &[], LISTS_DIFFERENCE).map_err(failure)?;
    match result.breps.len() {
        1 => Ok(result.breps.remove(0)),
        count => Err(super::Failure::Error(format!("corte múltiple: {count} cuerpos en vez de 1"))),
    }
}

fn bolt_pattern(k: &mut Kernel) -> Built<Brep> {
    let plate = cuboid(k, [0.0; 3], PATTERN_PLATE_MAX)?;
    let mut holes = Vec::new();
    for x in PATTERN_COORDINATES {
        for y in PATTERN_COORDINATES {
            holes.push(through_cylinder(k, [x, y], PATTERN_HOLE_RADIUS, 0.0, PATTERN_PLATE_MAX[2])?);
        }
    }
    cut_all(k, plate, &holes)
}

/// The main run along x; `overshoot` lengthens it at both ends (for a bore).
fn main_pipe(k: &mut Kernel, radius: f64, overshoot: f64) -> Built<Brep> {
    let base = [-PIPE_LENGTH / 2.0 - overshoot, 0.0, 0.0];
    cylinder(k, base, [1.0, 0.0, 0.0], radius, PIPE_LENGTH + 2.0 * overshoot)
}

fn pipe_tee(k: &mut Kernel) -> Built<Brep> {
    let up = [0.0, 0.0, 1.0];
    let main = main_pipe(k, PIPE_OUTER_RADIUS, 0.0)?;
    let branch = cylinder(k, [0.0; 3], up, BRANCH_OUTER_RADIUS, BRANCH_HEIGHT)?;
    let outer = fuse(k, main, branch)?;
    let main_bore = main_pipe(k, PIPE_INNER_RADIUS, OVERSHOOT)?;
    let branch_bore = cylinder(k, [0.0; 3], up, BRANCH_INNER_RADIUS, BRANCH_HEIGHT + OVERSHOOT)?;
    // Overlapping tools in one boolean_lists call lose ~5% of the volume (measured), so the
    // two bores, which intersect each other, are cut one after the other.
    let tee = cut(k, outer, main_bore)?;
    cut(k, tee, branch_bore)
}
