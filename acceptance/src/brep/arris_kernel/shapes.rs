//! Extrude, revolve, sweep, loft, mirror, rigid motion and split cases built with arris.

use super::booleans::through_hole_plate;
use super::convert::{
    UNLIMITED, circle_loop, frame, point, profile, profile_loop, rigid_motion, vector, xy_plane_at, xz_plane,
};
use crate::brep::cases::CaseId;
use crate::brep::kernel::Failure;
use crate::brep::sketch;
use crate::brep::spec::*;
use arris::geom::{FrameLaw, Path, PathSegment, Profile};
use arris::math::{Axis, Frame, Point3, Reflection, Vec3};
use arris::ops::{LoftKind, extrude, fuse, loft, mirror, revolve, split, sweep, transform};
use arris::topo::{Body, Model};
use std::f64::consts::{FRAC_PI_4, TAU};

pub fn build(model: &mut Model, case: CaseId) -> Result<Vec<Body>, Failure> {
    let single = match case {
        CaseId::ExtrudeL => l_extrusion(model)?,
        CaseId::RevolveBowl => {
            let bowl = profile(xz_plane()?, profile_loop(&sketch::bowl_profile()));
            revolve(model, &bowl, Axis::z_at(Point3::origin()), TAU, &UNLIMITED)?.0
        }
        CaseId::SweepLine => {
            let path = Path {
                start: Point3::origin(),
                segments: vec![PathSegment::LineTo(point([0.0, 0.0, SWEEP_LINE_LENGTH]))],
            };
            let disc = profile(Frame::world(), circle_loop(SWEEP_PROFILE_RADIUS));
            sweep(model, &disc, &path, FrameLaw::default(), &UNLIMITED)?.0
        }
        CaseId::SweepArc => sweep_arc(model)?,
        CaseId::SweepHelix => sweep_helix(model)?,
        CaseId::LoftRuled => {
            let [bottom, top] = LOFT_RULED_HALF_SIDES;
            let sections = [square_at(0.0, bottom)?, square_at(LOFT_RULED_HEIGHT, top)?];
            loft(model, &sections, LoftKind::Ruled, false, &UNLIMITED)?.0
        }
        CaseId::LoftSmooth => {
            let sections: Vec<Profile> = LOFT_SMOOTH_SECTIONS
                .iter()
                .map(|&[z, radius]| Ok(profile(xy_plane_at(z)?, circle_loop(radius))))
                .collect::<Result<_, Failure>>()?;
            loft(model, &sections, LoftKind::Smooth, false, &UNLIMITED)?.0
        }
        CaseId::MirrorFuse => mirror_fuse(model)?,
        CaseId::Transform => {
            let part = through_hole_plate(model)?;
            transform(model, part, &rigid_motion(), &UNLIMITED)?.0
        }
        CaseId::SplitPlane => return split_plate(model),
        other => {
            return Err(Failure::Error(format!("{other:?} no es un caso de barrido")));
        }
    };
    Ok(vec![single])
}

pub fn l_extrusion(model: &mut Model) -> Result<Body, Failure> {
    let outline = profile(xz_plane()?, profile_loop(&sketch::l_profile()));
    Ok(extrude(model, &outline, Vec3::y(), L_DEPTH, &UNLIMITED)?.0)
}

fn square_at(z: f64, half: f64) -> Result<Profile, Failure> {
    Ok(profile(xy_plane_at(z)?, profile_loop(&sketch::square(half))))
}

fn sweep_arc(model: &mut Model) -> Result<Body, Failure> {
    let radius = SWEEP_ARC_RADIUS;
    let start = [radius, 0.0, 0.0];
    // The quarter turn about z starts heading along +y, the profile's normal.
    let disc = profile(frame(start, [0.0, 1.0, 0.0], [1.0, 0.0, 0.0])?, circle_loop(SWEEP_PROFILE_RADIUS));
    let via = point([radius * FRAC_PI_4.cos(), radius * FRAC_PI_4.sin(), 0.0]);
    let path = Path { start: point(start), segments: vec![PathSegment::ArcTo { via, to: point([0.0, radius, 0.0]) }] };
    Ok(sweep(model, &disc, &path, FrameLaw::default(), &UNLIMITED)?.0)
}

fn sweep_helix(model: &mut Model) -> Result<Body, Failure> {
    let start = [HELIX_RADIUS, 0.0, 0.0];
    // The wire's circle lies in the meridian (xz) plane, as a thread's profile does.
    let wire = profile(frame(start, [0.0, -1.0, 0.0], [1.0, 0.0, 0.0])?, circle_loop(HELIX_WIRE_RADIUS));
    let helix = PathSegment::Helix { axis: Axis::z_at(Point3::origin()), pitch: HELIX_PITCH, angle: HELIX_TURNS * TAU };
    let path = Path { start: point(start), segments: vec![helix] };
    let law = FrameLaw::FixedBinormal(Vec3::z_axis());
    Ok(sweep(model, &wire, &path, law, &UNLIMITED)?.0)
}

fn mirror_fuse(model: &mut Model) -> Result<Body, Failure> {
    let original = l_extrusion(model)?;
    let plane = Reflection::new(Point3::origin(), vector([1.0, 0.0, 0.0]))
        .map_err(|error| Failure::Error(format!("plano de simetría no válido: {error}")))?;
    let image = mirror(model, original, &plane, &UNLIMITED)?.0;
    Ok(fuse(model, original, image, &UNLIMITED)?.0)
}

fn split_plate(model: &mut Model) -> Result<Vec<Body>, Failure> {
    let part = through_hole_plate(model)?;
    let plane = Frame::from_z(point(SPLIT_POINT), vector(SPLIT_NORMAL))
        .map_err(|error| Failure::Error(format!("plano de corte no válido: {error}")))?;
    let halves = split(model, part, &plane, &UNLIMITED)?;
    Ok(vec![halves.positive, halves.negative])
}
