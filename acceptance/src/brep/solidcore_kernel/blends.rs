//! Fillet, chamfer, shell and face-offset cases, and the blend helpers the parts share.

use super::booleans::{plate, through_hole_plate};
use super::geometry::cuboid;
use super::select::{self, near, radial};
use super::{Built, Failure, failure};
use crate::brep::cases::CaseId;
use crate::brep::spec::*;
use solidcore::blend::fillet_executive::api::fillet_edges;
use solidcore::offset::offset_executive::p2::{OffsetOptions, ShellOptions, shell_brep_simple};
use solidcore::query::api_queries::brep_is_manifold_solid;
use solidcore::{Brep, EdgeId, FaceId, Kernel};

/// `SmApiFilletEdges` cross-section codes.
const LINEAR_SECTION: u32 = 0;
const CIRCULAR_SECTION: u32 = 1;
/// G1 continuity and unit thumbweight: the defaults, used only by blend-curve sections.
const CONTINUITY: u32 = 1;
const THUMBWEIGHT: f64 = 1.0;

pub fn build(k: &mut Kernel, case: CaseId) -> Built<Brep> {
    match case {
        CaseId::FilletEdge | CaseId::ChamferEdge => cube_edge_blend(k, case == CaseId::FilletEdge),
        CaseId::FilletTopChain => {
            let mut body = plate(k)?;
            let top = PLATE_MAX[2];
            let edges = select::edges(k, &body, 4, "aristas superiores", |p| near(p.z, top))?;
            fillet(k, &mut body, &edges, TOP_FILLET_RADIUS)?;
            Ok(body)
        }
        CaseId::FilletHoleRim => {
            let mut body = through_hole_plate(k)?;
            let rim = rim_edges(k, &body, PLATE_CENTER, HOLE_RADIUS, PLATE_MAX[2])?;
            fillet(k, &mut body, &rim, RIM_FILLET_RADIUS)?;
            Ok(body)
        }
        CaseId::ShellOpenBox => open_enclosure(k, false),
        CaseId::ShellAfterFillet => open_enclosure(k, true),
        _ => Err(Failure::Unavailable(
            "local_operation (desplazar caras sueltas) exige almacenes de notificación del llamador; \
             sin envoltorio público simple"
                .to_string(),
        )),
    }
}

pub fn fillet(k: &mut Kernel, body: &mut Brep, edges: &[EdgeId], radius: f64) -> Built<()> {
    fillet_edges(k, body, edges, radius, CIRCULAR_SECTION, CONTINUITY, THUMBWEIGHT).map_err(failure)?;
    still_solid(body, "redondeo")
}

/// A rolling-ball blend with a straight cross-section: a chamfer whose legs are `distance`.
pub fn chamfer(k: &mut Kernel, body: &mut Brep, edges: &[EdgeId], distance: f64) -> Built<()> {
    fillet_edges(k, body, edges, distance, LINEAR_SECTION, CONTINUITY, THUMBWEIGHT).map_err(failure)?;
    still_solid(body, "chaflán")
}

/// solidcore's blend can report success yet leave a broken body; catch it at the step that
/// broke it, so later steps do not fail with a misleading selection error.
fn still_solid(body: &Brep, operation: &str) -> Built<()> {
    match brep_is_manifold_solid(body) {
        Ok(true) => Ok(()),
        Ok(false) => Err(Failure::Error(format!(
            "{operation}: fillet_edges devolvió Ok pero el cuerpo ya no es un sólido manifold ({} caras)",
            body.face_list().len()
        ))),
        Err(error) => Err(failure(error)),
    }
}

/// The circular edges of radius `radius` about the z axis through `center`, at height `z`.
pub fn rim_edges(k: &Kernel, body: &Brep, center: [f64; 2], radius: f64, z: f64) -> Built<Vec<EdgeId>> {
    let on_rim = |p: solidcore::math::Point3| near(p.z, z) && near(radial(p, center), radius);
    let edges = select::edges(k, body, 1, "borde circular", on_rim);
    // A full circle may be split into two arcs by the modeller.
    edges.or_else(|_| select::edges(k, body, 2, "borde circular", on_rim))
}

fn cube_edge_blend(k: &mut Kernel, is_fillet: bool) -> Built<Brep> {
    let mut body = cuboid(k, [0.0; 3], [CUBE_SIZE; 3])?;
    let on_edge = |p: solidcore::math::Point3| near(p.x, CUBE_SIZE) && near(p.y, CUBE_SIZE);
    let edge = select::edges(k, &body, 1, "arista vertical", on_edge)?;
    if is_fillet {
        fillet(k, &mut body, &edge, EDGE_FILLET_RADIUS)?;
    } else {
        chamfer(k, &mut body, &edge, CHAMFER_DISTANCE)?;
    }
    Ok(body)
}

fn open_enclosure(k: &mut Kernel, rounded_corners: bool) -> Built<Brep> {
    let mut body = cuboid(k, [0.0; 3], ENCLOSURE_MAX)?;
    if rounded_corners {
        let [width, depth, _] = ENCLOSURE_MAX;
        let vertical =
            |p: solidcore::math::Point3| (near(p.x, 0.0) || near(p.x, width)) && (near(p.y, 0.0) || near(p.y, depth));
        let corners = select::edges(k, &body, 4, "aristas verticales", vertical)?;
        fillet(k, &mut body, &corners, ENCLOSURE_CORNER_RADIUS)?;
    }
    let top = select::faces(k, &body, 1, "cara superior", |p| near(p.z, ENCLOSURE_MAX[2]))?;
    shell_inward(k, &body, &top)
}

fn shell_inward(k: &mut Kernel, body: &Brep, openings: &[FaceId]) -> Built<Brep> {
    let options = ShellOptions {
        offset: OffsetOptions { distance: -WALL_THICKNESS, extend_convex_edges: true, merge_results: true },
        create_offset_solid: false,
        merge_sheet_side_walls: false,
    };
    shell_brep_simple(k, body, options, openings).map_err(failure)
}
