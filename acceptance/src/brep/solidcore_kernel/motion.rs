//! Mirror, rigid-motion and split-by-plane cases.

use super::booleans::{fuse, through_hole_plate};
use super::geometry::{Frame, place, rigid_motion};
use super::sweeps::l_extrusion;
use super::{Built, Failure, failure};
use crate::brep::cases::CaseId;
use solidcore::topology::brep::mirror::mirror;
use solidcore::{Brep, Kernel};

pub fn build(k: &mut Kernel, case: CaseId) -> Built<Brep> {
    match case {
        CaseId::MirrorFuse => {
            let original = l_extrusion(k)?;
            let mut image = l_extrusion(k)?;
            // The placement's xy plane is the mirror plane: here x = 0.
            let plane = Frame::at([0.0; 3], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]);
            mirror(k, &mut image, &plane.placement()).map_err(failure)?;
            fuse(k, original, image)
        }
        _ => {
            let plate = through_hole_plate(k)?;
            place(k, plate, &rigid_motion())
        }
    }
}

/// solidcore's only plane split, `SmApiCut` (`topology::brep::cutting::cut`), trims the body
/// and leaves the cut open (no cap face: a non-manifold shell of zero volume), so it cannot
/// give two solids.
pub fn split() -> Built<Vec<Brep>> {
    Err(Failure::Unavailable(
        "SmApiCut recorta sin tapar el corte (cuerpo abierto, volumen 0); no hay partición en dos sólidos".to_string(),
    ))
}
