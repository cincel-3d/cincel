//! Multi-step real parts: the motor-mount bracket, the hex nut and the flange.

use super::Built;
use super::blends::{chamfer, fillet, rim_edges};
use super::booleans::{cut_all, fuse};
use super::geometry::{Frame, cylinder, through_cylinder};
use super::select::{self, near};
use super::sweeps::{l_extrusion, prism};
use crate::brep::cases::CaseId;
use crate::brep::sketch;
use crate::brep::spec::*;
use solidcore::math::Point3;
use solidcore::{Brep, Kernel};
use std::f64::consts::TAU;

const UP: [f64; 3] = [0.0, 0.0, 1.0];
const ALONG_X: [f64; 3] = [1.0, 0.0, 0.0];

pub fn build(k: &mut Kernel, case: CaseId) -> Built<Brep> {
    match case {
        CaseId::MotorBracket => motor_bracket(k),
        CaseId::HexNut => hex_nut(k),
        _ => flange(k),
    }
}

fn motor_bracket(k: &mut Kernel) -> Built<Brep> {
    let plate = l_extrusion(k)?;
    let boss = cylinder(k, BRACKET_BOSS_CENTER, ALONG_X, BRACKET_BOSS_RADIUS, BRACKET_BOSS_LENGTH)?;
    let body = fuse(k, plate, boss)?;
    let [_, boss_y, boss_z] = BRACKET_BOSS_CENTER;
    let mut tools = vec![cylinder(k, [-OVERSHOOT, boss_y, boss_z], ALONG_X, BRACKET_BORE_RADIUS, BRACKET_BORE_LENGTH)?];
    for y in BRACKET_HOLE_YS {
        let hole_base = [BRACKET_HOLE_X, y, -OVERSHOOT];
        tools.push(cylinder(k, hole_base, UP, BRACKET_HOLE_RADIUS, BRACKET_HOLE_LENGTH)?);
        let well_base = [BRACKET_HOLE_X, y, BRACKET_WELL_BASE_Z];
        tools.push(cylinder(k, well_base, UP, BRACKET_WELL_RADIUS, BRACKET_WELL_LENGTH)?);
    }
    let mut body = cut_all(k, body, &tools)?;
    let [bend_x, bend_z] = L_PROFILE[3];
    let bend = select::edges(k, &body, 1, "arista del pliegue", |p| near(p.x, bend_x) && near(p.z, bend_z))?;
    fillet(k, &mut body, &bend, BRACKET_BEND_FILLET)?;
    let mut rims = Vec::new();
    for y in BRACKET_HOLE_YS {
        rims.extend(rim_edges(k, &body, [BRACKET_HOLE_X, y], BRACKET_WELL_RADIUS, bend_z)?);
    }
    fillet(k, &mut body, &rims, BRACKET_RIM_FILLET)?;
    let lip_x = BRACKET_BOSS_CENTER[0] + BRACKET_BOSS_LENGTH;
    let on_lip = |p: Point3| near(p.x, lip_x) && near((p.y - boss_y).hypot(p.z - boss_z), BRACKET_BOSS_RADIUS);
    let lip = select::edges(k, &body, 1, "borde del saliente", on_lip)?;
    chamfer(k, &mut body, &lip, BRACKET_LIP_CHAMFER)?;
    Ok(body)
}

fn hex_nut(k: &mut Kernel) -> Built<Brep> {
    let flat = Frame::at([0.0; 3], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]);
    let blank = prism(k, &sketch::hexagon(), &flat, UP, NUT_HEIGHT)?;
    let bore = through_cylinder(k, [0.0, 0.0], NUT_BORE_RADIUS, 0.0, NUT_HEIGHT)?;
    let mut body = cut_all(k, blank, &[bore])?;
    let mut rims = rim_edges(k, &body, [0.0, 0.0], NUT_BORE_RADIUS, 0.0)?;
    rims.extend(rim_edges(k, &body, [0.0, 0.0], NUT_BORE_RADIUS, NUT_HEIGHT)?);
    chamfer(k, &mut body, &rims, NUT_CHAMFER)?;
    Ok(body)
}

fn flange(k: &mut Kernel) -> Built<Brep> {
    let disc = cylinder(k, [0.0; 3], UP, FLANGE_RADIUS, FLANGE_THICKNESS)?;
    let hub = cylinder(k, [0.0, 0.0, HUB_BASE_Z], UP, HUB_RADIUS, HUB_TOP_Z - HUB_BASE_Z)?;
    let body = fuse(k, disc, hub)?;
    let mut tools = vec![through_cylinder(k, [0.0, 0.0], FLANGE_BORE_RADIUS, 0.0, HUB_TOP_Z)?];
    for index in 0..BOLT_COUNT {
        let angle = TAU * index as f64 / BOLT_COUNT as f64;
        let center = [BOLT_CIRCLE_RADIUS * angle.cos(), BOLT_CIRCLE_RADIUS * angle.sin()];
        tools.push(through_cylinder(k, center, BOLT_HOLE_RADIUS, 0.0, FLANGE_THICKNESS)?);
    }
    let mut body = cut_all(k, body, &tools)?;
    let root = rim_edges(k, &body, [0.0, 0.0], HUB_RADIUS, FLANGE_THICKNESS)?;
    fillet(k, &mut body, &root, HUB_FILLET_RADIUS)?;
    let rim = rim_edges(k, &body, [0.0, 0.0], FLANGE_RADIUS, FLANGE_THICKNESS)?;
    fillet(k, &mut body, &rim, FLANGE_RIM_FILLET_RADIUS)?;
    Ok(body)
}
