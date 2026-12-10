//! Collects what the runner judges from an arris part: exact volume, the arris checker's
//! verdict, one tessellation of all its bodies, and its STEP text.

use super::convert::UNLIMITED;
use crate::brep::kernel::{Evidence, MESH_CHORD, Probe};
use crate::mesh_check::TriMesh;
use arris::check::{Level, check};
use arris::ops::measure::mass_properties;
use arris::topo::{Body, Model};

/// A built part: the model that owns it and its bodies (two after a split).
pub struct ArrisPart {
    pub model: Model,
    pub bodies: Vec<Body>,
}

pub fn gather(part: &ArrisPart) -> Evidence {
    Evidence { exact_volume: volume(part), self_check: self_check(part), mesh: mesh(part), step: step(part) }
}

fn volume(part: &ArrisPart) -> Probe<f64> {
    let mut total = 0.0;
    for &body in &part.bodies {
        match mass_properties(&part.model, body, &UNLIMITED) {
            Ok(properties) => total += properties.volume,
            Err(error) => return Probe::Failed(error.to_string()),
        }
    }
    Probe::Done(total)
}

/// The full-level checker on every body; a pair of faces it cannot decide counts against it.
fn self_check(part: &ArrisPart) -> Probe<()> {
    for &body in &part.bodies {
        let report = check(&part.model, body, Level::Full);
        if let Some(violation) = report.violations().first() {
            return Probe::Failed(format!("{} violaciones, la primera: {violation}", report.violations().len()));
        }
        if let Some(unchecked) = report.unchecked().first() {
            return Probe::Failed(format!("sin decidir: {unchecked}"));
        }
    }
    Probe::Done(())
}

fn mesh(part: &ArrisPart) -> Probe<Vec<TriMesh>> {
    let mut meshes = Vec::with_capacity(part.bodies.len());
    for &body in &part.bodies {
        match arris::mesh::tessellate(&part.model, body, MESH_CHORD, &UNLIMITED) {
            Ok(piece) => {
                meshes.push(TriMesh { positions: piece.positions().to_vec(), triangles: piece.triangles().to_vec() })
            }
            Err(error) => return Probe::Failed(error.to_string()),
        }
    }
    Probe::Done(meshes)
}

fn step(part: &ArrisPart) -> Probe<String> {
    match arris::io::step::write(&part.model, &part.bodies) {
        Ok(text) => Probe::Done(text),
        Err(error) => Probe::Failed(error.to_string()),
    }
}
