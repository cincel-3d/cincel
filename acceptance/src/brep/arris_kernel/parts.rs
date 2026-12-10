//! The multi-step real parts built with arris: motor-mount bracket, hex nut and flange.

use super::convert::{UNLIMITED, cylinder, profile, profile_loop, through_z, xy_plane_at};
use super::select::{EdgeAt, edges};
use super::shapes::l_extrusion;
use crate::brep::cases::CaseId;
use crate::brep::kernel::Failure;
use crate::brep::sketch;
use crate::brep::spec::*;
use arris::math::Vec3;
use arris::ops::{chamfer, cut, cut_many, extrude, fillet, fuse};
use arris::topo::{Body, Model};
use std::f64::consts::TAU;

const ALONG_X: [f64; 3] = [1.0, 0.0, 0.0];
const UP: [f64; 3] = [0.0, 0.0, 1.0];

pub fn build(model: &mut Model, case: CaseId) -> Result<Body, Failure> {
    match case {
        CaseId::MotorBracket => motor_bracket(model),
        CaseId::HexNut => hex_nut(model),
        CaseId::Flange => flange(model),
        other => Err(Failure::Error(format!("{other:?} no es una pieza real"))),
    }
}

fn motor_bracket(model: &mut Model) -> Result<Body, Failure> {
    let plate = l_extrusion(model)?;
    let boss = cylinder(model, BRACKET_BOSS_CENTER, ALONG_X, BRACKET_BOSS_RADIUS, BRACKET_BOSS_LENGTH)?;
    let body = fuse(model, plate, boss, &UNLIMITED)?.0;
    let [_, boss_y, boss_z] = BRACKET_BOSS_CENTER;
    let mut tools =
        vec![cylinder(model, [-OVERSHOOT, boss_y, boss_z], ALONG_X, BRACKET_BORE_RADIUS, BRACKET_BORE_LENGTH)?];
    for y in BRACKET_HOLE_YS {
        let hole_base = [BRACKET_HOLE_X, y, -OVERSHOOT];
        tools.push(cylinder(model, hole_base, UP, BRACKET_HOLE_RADIUS, BRACKET_HOLE_LENGTH)?);
        let well_base = [BRACKET_HOLE_X, y, BRACKET_WELL_BASE_Z];
        tools.push(cylinder(model, well_base, UP, BRACKET_WELL_RADIUS, BRACKET_WELL_LENGTH)?);
    }
    let body = cut_many(model, body, &tools, &UNLIMITED)?.0;
    // The L's inner corner, where the base leg's top (z = 8) meets the upright.
    let [bend_x, bend_z] = L_PROFILE[3];
    let bend = edges(model, body, &[EdgeAt::Midpoint([bend_x, L_DEPTH / 2.0, bend_z])])?;
    let body = fillet(model, body, &bend, BRACKET_BEND_FILLET, &UNLIMITED)?.0;
    let rims: Vec<EdgeAt> = BRACKET_HOLE_YS
        .iter()
        .map(|&y| EdgeAt::ZCircle { center: [BRACKET_HOLE_X, y], radius: BRACKET_WELL_RADIUS, z: bend_z })
        .collect();
    let rim_edges = edges(model, body, &rims)?;
    let body = fillet(model, body, &rim_edges, BRACKET_RIM_FILLET, &UNLIMITED)?.0;
    let lip_x = BRACKET_BOSS_CENTER[0] + BRACKET_BOSS_LENGTH;
    let lip = EdgeAt::XCircle { center: [boss_y, boss_z], radius: BRACKET_BOSS_RADIUS, x: lip_x };
    let lip_edge = edges(model, body, &[lip])?;
    Ok(chamfer(model, body, &lip_edge, BRACKET_LIP_CHAMFER, &UNLIMITED)?.0)
}

fn hex_nut(model: &mut Model) -> Result<Body, Failure> {
    let hexagon = profile(xy_plane_at(0.0)?, profile_loop(&sketch::hexagon()));
    let prism = extrude(model, &hexagon, Vec3::z(), NUT_HEIGHT, &UNLIMITED)?.0;
    let bore = through_z(model, [0.0, 0.0], NUT_BORE_RADIUS, 0.0, NUT_HEIGHT)?;
    let nut = cut(model, prism, bore, &UNLIMITED)?.0;
    let rim = |z: f64| EdgeAt::ZCircle { center: [0.0, 0.0], radius: NUT_BORE_RADIUS, z };
    let rims = edges(model, nut, &[rim(0.0), rim(NUT_HEIGHT)])?;
    Ok(chamfer(model, nut, &rims, NUT_CHAMFER, &UNLIMITED)?.0)
}

fn flange(model: &mut Model) -> Result<Body, Failure> {
    let disc = cylinder(model, [0.0; 3], UP, FLANGE_RADIUS, FLANGE_THICKNESS)?;
    let hub = cylinder(model, [0.0, 0.0, HUB_BASE_Z], UP, HUB_RADIUS, HUB_TOP_Z - HUB_BASE_Z)?;
    let body = fuse(model, disc, hub, &UNLIMITED)?.0;
    let mut tools = vec![through_z(model, [0.0, 0.0], FLANGE_BORE_RADIUS, 0.0, HUB_TOP_Z)?];
    for index in 0..BOLT_COUNT {
        let angle = TAU * index as f64 / BOLT_COUNT as f64;
        let center = [BOLT_CIRCLE_RADIUS * angle.cos(), BOLT_CIRCLE_RADIUS * angle.sin()];
        tools.push(through_z(model, center, BOLT_HOLE_RADIUS, 0.0, FLANGE_THICKNESS)?);
    }
    let body = cut_many(model, body, &tools, &UNLIMITED)?.0;
    let circle = |radius: f64| EdgeAt::ZCircle { center: [0.0, 0.0], radius, z: FLANGE_THICKNESS };
    let root = edges(model, body, &[circle(HUB_RADIUS)])?;
    let body = fillet(model, body, &root, HUB_FILLET_RADIUS, &UNLIMITED)?.0;
    let rim = edges(model, body, &[circle(FLANGE_RADIUS)])?;
    Ok(fillet(model, body, &rim, FLANGE_RIM_FILLET_RADIUS, &UNLIMITED)?.0)
}
