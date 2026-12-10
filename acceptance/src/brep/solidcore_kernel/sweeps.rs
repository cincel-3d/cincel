//! Extrude, revolve, sweep and loft cases.

use super::geometry::{Frame, loop_curves, point, views};
use super::{Built, failure};
use crate::brep::cases::CaseId;
use crate::brep::sketch::{self, PlanarLoop};
use crate::brep::spec::*;
use solidcore::curve::curve::Curve;
use solidcore::math::{Point3, Vec3};
use solidcore::primitive::api_curves::{HelixParams, create_arc, create_circle, create_helix, create_line_segment};
use solidcore::primitive::primitive_creation::SweepOptions;
use solidcore::sweep::api_brep::{create_curve_sweep, create_linear_sweep, create_pipe_sweep, create_rotational_sweep};
use solidcore::sweep::api_surfaces::create_skin_primitive;
use solidcore::{Brep, Kernel};

const FULL_TURN_DEGREES: f64 = 360.0;
const QUARTER_TURN_DEGREES: f64 = 90.0;
/// Largest deviation allowed between solidcore's B-spline helix and the exact helix (mm).
const HELIX_FIT_TOLERANCE: f64 = 1e-6;
/// Loft degree along the sweep direction: 1 is ruled; 2 is the smooth loft through 3 sections.
const RULED_DEGREE: usize = 1;
const SMOOTH_DEGREE: usize = 2;

pub fn build(k: &mut Kernel, case: CaseId) -> Built<Brep> {
    match case {
        CaseId::ExtrudeL => l_extrusion(k),
        CaseId::RevolveBowl => {
            let curves = loop_curves(&sketch::bowl_profile(), &Frame::xz([0.0; 3]))?;
            let up = Vec3::new(0.0, 0.0, 1.0);
            create_rotational_sweep(k, &views(&curves), Point3::new(0.0, 0.0, 0.0), up, FULL_TURN_DEGREES, true)
                .map_err(failure)
        }
        CaseId::SweepLine => {
            let end = Point3::new(0.0, 0.0, SWEEP_LINE_LENGTH);
            let path = Curve::from(create_line_segment(Point3::new(0.0, 0.0, 0.0), end).map_err(failure)?);
            create_pipe_sweep(k, SWEEP_PROFILE_RADIUS, Some(&path), true).map_err(failure)
        }
        CaseId::SweepArc => {
            let origin = Point3::new(0.0, 0.0, 0.0);
            let arc = create_arc(origin, SWEEP_ARC_RADIUS, 0.0, QUARTER_TURN_DEGREES).map_err(failure)?;
            create_pipe_sweep(k, SWEEP_PROFILE_RADIUS, Some(&Curve::from(arc)), true).map_err(failure)
        }
        CaseId::SweepHelix => helix_coil(k),
        CaseId::LoftRuled => {
            let [bottom, top] = LOFT_RULED_HALF_SIDES;
            let sections = [(0.0, sketch::square(bottom)), (LOFT_RULED_HEIGHT, sketch::square(top))];
            let mut curves = Vec::new();
            for (z, square) in &sections {
                curves.extend(loop_curves(square, &Frame::at([0.0, 0.0, *z], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]))?);
            }
            let side_count = sections[0].1.segments.len();
            loft(k, &[side_count; 2], &curves, RULED_DEGREE)
        }
        _ => {
            let mut circles = Vec::new();
            for [z, radius] in LOFT_SMOOTH_SECTIONS {
                circles.push(Curve::from(create_circle(Point3::new(0.0, 0.0, z), radius).map_err(failure)?));
            }
            loft(k, &[1; LOFT_SMOOTH_SECTIONS.len()], &circles, SMOOTH_DEGREE)
        }
    }
}

/// The L profile extruded along +y.
pub fn l_extrusion(k: &mut Kernel) -> Built<Brep> {
    prism(k, &sketch::l_profile(), &Frame::xz([0.0; 3]), [0.0, 1.0, 0.0], L_DEPTH)
}

/// A closed sketch laid in `frame` and swept straight along `direction` for `length`.
pub fn prism(k: &mut Kernel, profile: &PlanarLoop, frame: &Frame, direction: [f64; 3], length: f64) -> Built<Brep> {
    let curves = loop_curves(profile, frame)?;
    create_linear_sweep(k, &views(&curves), point(direction), length, true).map_err(failure)
}

fn loft(k: &mut Kernel, per_section: &[usize], curves: &[Curve], degree: usize) -> Built<Brep> {
    let skin = create_skin_primitive(k, per_section, &views(curves), degree, true).map_err(failure)?;
    Ok(skin.brep)
}

/// A wire circle in the xz plane at the helix start, swept where it lies along the helix.
fn helix_coil(k: &mut Kernel) -> Built<Brep> {
    let helix = create_helix(&HelixParams {
        origin: Point3::new(0.0, 0.0, 0.0),
        height: HELIX_PITCH * HELIX_TURNS,
        radius_start: HELIX_RADIUS,
        radius_end: HELIX_RADIUS,
        num_turns: HELIX_TURNS,
        right_handed: true,
        tolerance: HELIX_FIT_TOLERANCE,
    })
    .map_err(failure)?;
    let mut wire = create_circle(Point3::new(0.0, 0.0, 0.0), HELIX_WIRE_RADIUS).map_err(failure)?;
    wire.transform(&Frame::xz([HELIX_RADIUS, 0.0, 0.0]).placement(), None).map_err(failure)?;
    let wire = Curve::from(wire);
    let options = SweepOptions { cap_ends: true, profile_at_path_start: true, ..SweepOptions::default() };
    let swept = create_curve_sweep(k, &[Some(&wire)], Some(&Curve::from(helix)), None, None, Some(&options))
        .map_err(failure)?;
    Ok(swept.brep)
}
