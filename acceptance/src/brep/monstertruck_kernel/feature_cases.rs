//! The blend, sweep, loft, mirror, motion and split cases built with monstertruck.

use super::blends::{chamfer, fillet, near, radial_distance_z};
use super::booleans::{clip, fuse};
use super::shapes::{
    CIRCLE_DIVISION, SketchPlane, box_solid, disc, extrude_profile, moved, point, profile_face, profile_wire,
    rigid_motion, through_hole_plate, vector,
};
use crate::brep::cases::CaseId;
use crate::brep::kernel::Failure;
use crate::brep::sketch;
use crate::brep::spec::*;
use monstertruck::modeling::builder::{self, SweepAngle};
use monstertruck::modeling::{InnerSpace, Matrix3, Matrix4, Point3, Rad, Shell, Solid, SquareMatrix, Vector3, Wire};
use std::f64::consts::FRAC_PI_2;

const NO_SHELL: &str = "monstertruck 0.4.3 no tiene vaciado (shell) ni desplazamiento de caras";

pub fn build(case: CaseId) -> Result<Vec<Solid>, Failure> {
    let cube = || box_solid([0.0; 3], [CUBE_SIZE; 3]);
    let on_blended_edge = |p: Point3| near(p.x, CUBE_SIZE) && near(p.y, CUBE_SIZE);
    let single = |solid: Result<Solid, Failure>| solid.map(|solid| vec![solid]);
    match case {
        CaseId::FilletEdge => single(fillet(cube(), on_blended_edge, EDGE_FILLET_RADIUS)),
        CaseId::ChamferEdge => single(chamfer(cube(), on_blended_edge, CHAMFER_DISTANCE)),
        CaseId::FilletTopChain => {
            let on_top = |p: Point3| near(p.z, PLATE_MAX[2]);
            single(fillet(box_solid([0.0; 3], PLATE_MAX), on_top, TOP_FILLET_RADIUS))
        }
        CaseId::FilletHoleRim => {
            let on_rim = |p: Point3| near(p.z, PLATE_MAX[2]) && near(radial_distance_z(p, PLATE_CENTER), HOLE_RADIUS);
            single(fillet(through_hole_plate()?, on_rim, RIM_FILLET_RADIUS))
        }
        CaseId::ShellOpenBox | CaseId::ShellAfterFillet | CaseId::OffsetFaces => {
            Err(Failure::Unavailable(NO_SHELL.to_owned()))
        }
        CaseId::SplitPlane => split_plate(),
        _ => single(swept_case(case)),
    }
}

fn swept_case(case: CaseId) -> Result<Solid, Failure> {
    let l_extrusion = || extrude_profile(&SketchPlane::xz(), &sketch::l_profile(), Vector3::unit_y() * L_DEPTH);
    match case {
        CaseId::ExtrudeL => l_extrusion(),
        CaseId::RevolveBowl => {
            // The xz plane faces -y, but a turn about +z moves its x > 0 side towards +y: a
            // revolve, like an extrusion, is inside out unless the face looks along the motion.
            let face = profile_face(&SketchPlane::xz(), &sketch::bowl_profile())?.inverse();
            Ok(builder::revolve(
                &face,
                Point3::new(0.0, 0.0, 0.0),
                Vector3::unit_z(),
                SweepAngle::Closed,
                CIRCLE_DIVISION,
            ))
        }
        // No sweep along a path: a straight sweep is an extrusion of the circle.
        CaseId::SweepLine => {
            let circle = disc(Point3::new(0.0, 0.0, 0.0), Vector3::unit_z(), SWEEP_PROFILE_RADIUS)?;
            Ok(builder::extrude(&circle, Vector3::unit_z() * SWEEP_LINE_LENGTH))
        }
        // No sweep along a path: a circle swept along an arc about z is that circle revolved.
        CaseId::SweepArc => {
            let circle = disc(Point3::new(SWEEP_ARC_RADIUS, 0.0, 0.0), Vector3::unit_y(), SWEEP_PROFILE_RADIUS)?;
            let quarter = SweepAngle::Partial(Rad(FRAC_PI_2));
            Ok(builder::revolve(&circle, Point3::new(0.0, 0.0, 0.0), Vector3::unit_z(), quarter, 1))
        }
        CaseId::SweepHelix => {
            Err(Failure::Unavailable("monstertruck 0.4.3 no barre perfiles a lo largo de una hélice".to_owned()))
        }
        CaseId::LoftRuled => loft_ruled(),
        CaseId::LoftSmooth => loft_smooth(),
        CaseId::MirrorFuse => {
            let original = l_extrusion()?;
            let mut image = moved(&original, Matrix4::from_nonuniform_scale(-1.0, 1.0, 1.0));
            // A reflection reverses handedness, so the copied faces point inward until flipped.
            image.not();
            fuse(&original, &image)
        }
        CaseId::Transform => Ok(moved(&through_hole_plate()?, rigid_motion())),
        other => Err(Failure::Error(format!("caso {other:?} sin ruta en el adaptador de monstertruck"))),
    }
}

/// Closes a lofted side shell with planar caps on its first and last section wires.
fn capped(mut sides: Shell, first: &Wire, last: &Wire) -> Result<Solid, Failure> {
    let cap = |wire: &Wire| {
        builder::try_attach_plane(std::slice::from_ref(wire))
            .map_err(|error| Failure::Refused(format!("tapa: {error}")))
    };
    // Sections run counter-clockwise seen from above, so the bottom cap must face down.
    sides.push(cap(first)?.inverse());
    sides.push(cap(last)?);
    Solid::try_new(vec![sides]).map_err(|error| Failure::Refused(format!("sólido de transición: {error}")))
}

fn loft_ruled() -> Result<Solid, Failure> {
    let [bottom_half, top_half] = LOFT_RULED_HALF_SIDES;
    let bottom = profile_wire(&SketchPlane::horizontal(0.0), &sketch::square(bottom_half));
    let top = profile_wire(&SketchPlane::horizontal(LOFT_RULED_HEIGHT), &sketch::square(top_half));
    let sides =
        builder::try_wire_homotopy(&bottom, &top).map_err(|error| Failure::Refused(format!("homotopía: {error}")))?;
    capped(sides, &bottom, &top)
}

fn loft_smooth() -> Result<Solid, Failure> {
    let sections: Vec<Wire> = LOFT_SMOOTH_SECTIONS
        .iter()
        .map(|&[height, radius]| {
            let seed = builder::vertex(Point3::new(radius, 0.0, height));
            builder::revolve(
                &seed,
                Point3::new(0.0, 0.0, height),
                Vector3::unit_z(),
                SweepAngle::Closed,
                CIRCLE_DIVISION,
            )
        })
        .collect();
    let sides = builder::try_skin_wires(&sections).map_err(|error| Failure::Refused(format!("piel: {error}")))?;
    capped(sides, &sections[0], &sections[sections.len() - 1])
}

/// Both halves of the through-hole plate on either side of the oblique split plane.
fn split_plate() -> Result<Vec<Solid>, Failure> {
    let plate = through_hole_plate()?;
    let world_to_clip = plane_frame(point(SPLIT_POINT), vector(SPLIT_NORMAL))
        .invert()
        .ok_or_else(|| Failure::Error("marco del plano de corte no invertible".to_owned()))?;
    Ok(vec![clip(&plate, world_to_clip, true)?, clip(&plate, world_to_clip, false)?])
}

/// The rigid frame with its origin at `origin` and its z axis along `normal`.
fn plane_frame(origin: Point3, normal: Vector3) -> Matrix4 {
    let z = normal.normalize();
    let x = if z.x.abs() < 0.9 { Vector3::unit_x() } else { Vector3::unit_y() };
    let x = (x - z * x.dot(z)).normalize();
    let rotation = Matrix4::from(Matrix3::from_cols(x, z.cross(x), z));
    Matrix4::from_translation(Vector3::new(origin.x, origin.y, origin.z)) * rotation
}
