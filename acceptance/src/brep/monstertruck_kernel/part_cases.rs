//! The multi-step real parts (motor bracket, hex nut, flange) built with monstertruck.

use super::blends::{chamfer, fillet, near, radial_distance_z};
use super::booleans::{cut, cut_all, fuse};
use super::shapes::{SketchPlane, cylinder, extrude_profile};
use crate::brep::cases::CaseId;
use crate::brep::kernel::Failure;
use crate::brep::sketch;
use crate::brep::spec::*;
use monstertruck::modeling::{Point3, Solid, Vector3};
use std::f64::consts::TAU;

const UP: [f64; 3] = [0.0, 0.0, 1.0];
const ALONG_X: [f64; 3] = [1.0, 0.0, 0.0];

pub fn build(case: CaseId) -> Result<Solid, Failure> {
    match case {
        CaseId::MotorBracket => motor_bracket(),
        CaseId::HexNut => hex_nut(),
        CaseId::Flange => flange(),
        other => Err(Failure::Error(format!("caso {other:?} sin ruta en el adaptador de monstertruck"))),
    }
}

fn bracket_cutters() -> Result<Vec<Solid>, Failure> {
    let [_, boss_y, boss_z] = BRACKET_BOSS_CENTER;
    let mut cutters = vec![cylinder([-OVERSHOOT, boss_y, boss_z], ALONG_X, BRACKET_BORE_RADIUS, BRACKET_BORE_LENGTH)?];
    for y in BRACKET_HOLE_YS {
        let hole_base = [BRACKET_HOLE_X, y, -OVERSHOOT];
        cutters.push(cylinder(hole_base, UP, BRACKET_HOLE_RADIUS, BRACKET_HOLE_LENGTH)?);
        let well_base = [BRACKET_HOLE_X, y, BRACKET_WELL_BASE_Z];
        cutters.push(cylinder(well_base, UP, BRACKET_WELL_RADIUS, BRACKET_WELL_LENGTH)?);
    }
    Ok(cutters)
}

fn motor_bracket() -> Result<Solid, Failure> {
    let plate = extrude_profile(&SketchPlane::xz(), &sketch::l_profile(), Vector3::unit_y() * L_DEPTH)?;
    let boss = cylinder(BRACKET_BOSS_CENTER, ALONG_X, BRACKET_BOSS_RADIUS, BRACKET_BOSS_LENGTH)?;
    let body = cut_all(fuse(&plate, &boss)?, &bracket_cutters()?)?;
    let [bend_x, bend_z] = L_PROFILE[3];
    let on_bend = |p: Point3| near(p.x, bend_x) && near(p.z, bend_z);
    let body = fillet(body, on_bend, BRACKET_BEND_FILLET)?;
    let leg_top = L_PROFILE[2][1];
    let on_well_rim = |p: Point3| {
        near(p.z, leg_top)
            && BRACKET_HOLE_YS.iter().any(|&y| near(radial_distance_z(p, [BRACKET_HOLE_X, y]), BRACKET_WELL_RADIUS))
    };
    let body = fillet(body, on_well_rim, BRACKET_RIM_FILLET)?;
    let boss_end = BRACKET_BOSS_CENTER[0] + BRACKET_BOSS_LENGTH;
    let [_, axis_y, axis_z] = BRACKET_BOSS_CENTER;
    let on_lip = |p: Point3| near(p.x, boss_end) && near((p.y - axis_y).hypot(p.z - axis_z), BRACKET_BOSS_RADIUS);
    chamfer(body, on_lip, BRACKET_LIP_CHAMFER)
}

fn hex_nut() -> Result<Solid, Failure> {
    let prism = extrude_profile(&SketchPlane::horizontal(0.0), &sketch::hexagon(), Vector3::unit_z() * NUT_HEIGHT)?;
    let bore = cylinder([0.0, 0.0, -OVERSHOOT], UP, NUT_BORE_RADIUS, NUT_HEIGHT + 2.0 * OVERSHOOT)?;
    let nut = cut(&prism, &bore)?;
    let on_bore_rim = |p: Point3| {
        (near(p.z, 0.0) || near(p.z, NUT_HEIGHT)) && near(radial_distance_z(p, [0.0, 0.0]), NUT_BORE_RADIUS)
    };
    chamfer(nut, on_bore_rim, NUT_CHAMFER)
}

fn flange_cutters() -> Result<Vec<Solid>, Failure> {
    let bore_height = HUB_TOP_Z + 2.0 * OVERSHOOT;
    let mut cutters = vec![cylinder([0.0, 0.0, -OVERSHOOT], UP, FLANGE_BORE_RADIUS, bore_height)?];
    for index in 0..BOLT_COUNT {
        let angle = TAU * index as f64 / BOLT_COUNT as f64;
        let base = [BOLT_CIRCLE_RADIUS * angle.cos(), BOLT_CIRCLE_RADIUS * angle.sin(), -OVERSHOOT];
        cutters.push(cylinder(base, UP, BOLT_HOLE_RADIUS, FLANGE_THICKNESS + 2.0 * OVERSHOOT)?);
    }
    Ok(cutters)
}

fn flange() -> Result<Solid, Failure> {
    let disc = cylinder([0.0; 3], UP, FLANGE_RADIUS, FLANGE_THICKNESS)?;
    let hub = cylinder([0.0, 0.0, HUB_BASE_Z], UP, HUB_RADIUS, HUB_TOP_Z - HUB_BASE_Z)?;
    let body = cut_all(fuse(&disc, &hub)?, &flange_cutters()?)?;
    let on_circle =
        |radius: f64| move |p: Point3| near(p.z, FLANGE_THICKNESS) && near(radial_distance_z(p, [0.0, 0.0]), radius);
    let body = fillet(body, on_circle(HUB_RADIUS), HUB_FILLET_RADIUS)?;
    fillet(body, on_circle(FLANGE_RADIUS), FLANGE_RIM_FILLET_RADIUS)
}
