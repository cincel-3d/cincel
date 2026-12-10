//! Booleans of turned operands and of operands that share faces, edges or tangent lines.

use super::Built;
use super::booleans::{cut, fuse, plate};
use super::geometry::{Frame, cuboid, cylinder, place, rigid_motion};
use crate::brep::cases::CaseId;
use crate::brep::spec::*;
use solidcore::{Brep, Kernel};
use std::f64::consts::FRAC_PI_4;

pub fn build(k: &mut Kernel, case: CaseId) -> Built<Brep> {
    match case {
        CaseId::RotatedCut => rotated_cut(k),
        CaseId::TurnedSquareFuse => {
            let half = TURNED_SQUARE_HALF;
            let (min, max) = ([-half, -half, 0.0], [half, half, TURNED_SQUARE_HEIGHT]);
            let square = cuboid(k, min, max)?;
            let (sin, cos) = FRAC_PI_4.sin_cos();
            let turn = Frame::at([0.0; 3], [cos, sin, 0.0], [-sin, cos, 0.0]);
            let turned = cuboid(k, min, max)?;
            let turned = place(k, turned, &turn)?;
            fuse(k, square, turned)
        }
        CaseId::CoplanarFuse => contact_pair(k, COPLANAR_SECOND_BOX),
        CaseId::EdgeTouchFuse => contact_pair(k, EDGE_TOUCH_SECOND_BOX),
        CaseId::TangentCylinderFuse => {
            let plate = plate(k)?;
            let base = [0.0, PLATE_CENTER[1], PLATE_MAX[2] + TANGENT_CYLINDER_RADIUS];
            let rod = cylinder(k, base, [1.0, 0.0, 0.0], TANGENT_CYLINDER_RADIUS, PLATE_MAX[0])?;
            fuse(k, plate, rod)
        }
        _ => {
            let plate = plate(k)?;
            let [min, max] = POCKET_BOX;
            let pocket = cuboid(k, min, max)?;
            cut(k, plate, pocket)
        }
    }
}

/// Cube [-h, h]³ minus a z cylinder through it, both moved by the rigid motion first.
fn rotated_cut(k: &mut Kernel) -> Built<Brep> {
    let half = ROTATED_CUBE_HALF;
    let motion = rigid_motion();
    let cube = cuboid(k, [-half; 3], [half; 3])?;
    let cube = place(k, cube, &motion)?;
    let base = [0.0, 0.0, -half - OVERSHOOT];
    let hole = cylinder(k, base, [0.0, 0.0, 1.0], ROTATED_HOLE_RADIUS, 2.0 * (half + OVERSHOOT))?;
    let hole = place(k, hole, &motion)?;
    cut(k, cube, hole)
}

fn contact_pair(k: &mut Kernel, [min, max]: [[f64; 3]; 2]) -> Built<Brep> {
    let cube = cuboid(k, [0.0; 3], [CONTACT_CUBE_SIZE; 3])?;
    let other = cuboid(k, min, max)?;
    fuse(k, cube, other)
}
