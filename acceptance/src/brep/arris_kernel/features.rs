//! Fillet, chamfer, shell and offset cases built with arris.

use super::booleans::{plate, through_hole_plate};
use super::convert::{UNLIMITED, box_between};
use super::select::{EdgeAt, edges, face_at};
use crate::brep::cases::CaseId;
use crate::brep::kernel::Failure;
use crate::brep::spec::*;
use arris::ops::{ShellSide, chamfer, fillet, offset_faces, shell};
use arris::topo::{Body, Model};

pub fn build(model: &mut Model, case: CaseId) -> Result<Body, Failure> {
    let cube_edge = EdgeAt::Midpoint([CUBE_SIZE, CUBE_SIZE, CUBE_SIZE / 2.0]);
    match case {
        CaseId::FilletEdge => {
            let cube = box_between(model, [0.0; 3], [CUBE_SIZE; 3])?;
            let chosen = edges(model, cube, &[cube_edge])?;
            Ok(fillet(model, cube, &chosen, EDGE_FILLET_RADIUS, &UNLIMITED)?.0)
        }
        CaseId::FilletTopChain => {
            let plate = plate(model)?;
            let chosen = edges(model, plate, &[EdgeAt::Height(PLATE_MAX[2])])?;
            Ok(fillet(model, plate, &chosen, TOP_FILLET_RADIUS, &UNLIMITED)?.0)
        }
        CaseId::FilletHoleRim => {
            let part = through_hole_plate(model)?;
            let rim = EdgeAt::ZCircle { center: PLATE_CENTER, radius: HOLE_RADIUS, z: PLATE_MAX[2] };
            let chosen = edges(model, part, &[rim])?;
            Ok(fillet(model, part, &chosen, RIM_FILLET_RADIUS, &UNLIMITED)?.0)
        }
        CaseId::ChamferEdge => {
            let cube = box_between(model, [0.0; 3], [CUBE_SIZE; 3])?;
            let chosen = edges(model, cube, &[cube_edge])?;
            Ok(chamfer(model, cube, &chosen, CHAMFER_DISTANCE, &UNLIMITED)?.0)
        }
        CaseId::ShellOpenBox => {
            let enclosure = box_between(model, [0.0; 3], ENCLOSURE_MAX)?;
            open_top_shell(model, enclosure)
        }
        CaseId::ShellAfterFillet => {
            let enclosure = box_between(model, [0.0; 3], ENCLOSURE_MAX)?;
            let rounded = round_vertical_edges(model, enclosure)?;
            open_top_shell(model, rounded)
        }
        CaseId::OffsetFaces => offset_plate(model),
        other => Err(Failure::Error(format!("{other:?} no es un caso de acabado"))),
    }
}

fn round_vertical_edges(model: &mut Model, enclosure: Body) -> Result<Body, Failure> {
    let [width, depth, height] = ENCLOSURE_MAX;
    let corners = [[0.0, 0.0], [width, 0.0], [width, depth], [0.0, depth]];
    let probes: Vec<EdgeAt> = corners.iter().map(|&[x, y]| EdgeAt::Midpoint([x, y, height / 2.0])).collect();
    let chosen = edges(model, enclosure, &probes)?;
    Ok(fillet(model, enclosure, &chosen, ENCLOSURE_CORNER_RADIUS, &UNLIMITED)?.0)
}

fn open_top_shell(model: &mut Model, enclosure: Body) -> Result<Body, Failure> {
    let [width, depth, height] = ENCLOSURE_MAX;
    let top = face_at(model, enclosure, [width / 2.0, depth / 2.0, height])?;
    Ok(shell(model, enclosure, &[top], WALL_THICKNESS, ShellSide::Inward, &UNLIMITED)?.0)
}

/// Top face out by `TOP_FACE_OFFSET`, then the hole wall out (towards the axis) by `HOLE_WALL_OFFSET`.
fn offset_plate(model: &mut Model) -> Result<Body, Failure> {
    let part = through_hole_plate(model)?;
    let top = face_at(model, part, [PLATE_MAX[0] / 8.0, PLATE_MAX[1] / 8.0, PLATE_MAX[2]])?;
    let taller = offset_faces(model, part, &[top], TOP_FACE_OFFSET, &UNLIMITED)?.0;
    // One radian round the bore keeps the probe off the wall's seam.
    let probe_angle: f64 = 1.0;
    let wall_point = [
        PLATE_CENTER[0] + HOLE_RADIUS * probe_angle.cos(),
        PLATE_CENTER[1] + HOLE_RADIUS * probe_angle.sin(),
        PLATE_MAX[2] / 2.0,
    ];
    let wall = face_at(model, taller, wall_point)?;
    Ok(offset_faces(model, taller, &[wall], HOLE_WALL_OFFSET, &UNLIMITED)?.0)
}
