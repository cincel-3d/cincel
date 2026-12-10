//! What monstertruck can say about a built part: its own topology/geometry checks, a strict
//! tessellation and a STEP AP214 export. It integrates no volume on the exact B-rep.

use crate::brep::kernel::{Evidence, MESH_CHORD, Probe};
use crate::mesh_check::TriMesh;
use monstertruck::meshing::prelude::{OptimizingFilter, PolygonMesh, shell_to_polygon_strict};
use monstertruck::modeling::{ShellCondition, Solid, TOLERANCE};
use monstertruck::step::save::{CompleteStepDisplay, StepHeaderDescriptor, StepModels};
use std::panic::{AssertUnwindSafe, catch_unwind};

pub fn gather(part: &[Solid]) -> Evidence {
    Evidence {
        exact_volume: Probe::Unavailable,
        self_check: self_check(part),
        mesh: guarded("teselado", || part.iter().map(tessellate).collect()),
        step: guarded("STEP", || Ok(step_text(part))),
    }
}

/// Runs one evidence step so a panic in it spoils only that probe, not the others.
fn guarded<T>(what: &str, probe: impl FnOnce() -> Result<T, String>) -> Probe<T> {
    match catch_unwind(AssertUnwindSafe(probe)) {
        Ok(Ok(value)) => Probe::Done(value),
        Ok(Err(reason)) => Probe::Failed(reason),
        Err(_) => Probe::Failed(format!("pánico durante {what}")),
    }
}

/// Every shell closed, and every edge's curve meeting its vertices and lying on its faces.
fn self_check(part: &[Solid]) -> Probe<()> {
    guarded("comprobación", || {
        for (index, solid) in part.iter().enumerate() {
            for shell in solid.boundaries() {
                let condition = shell.shell_condition();
                if condition != ShellCondition::Closed {
                    return Err(format!("sólido {index}: cáscara {condition:?}, no Closed"));
                }
            }
            if !solid.is_geometric_consistent() {
                return Err(format!("sólido {index}: geometría inconsistente (is_geometric_consistent = false)"));
            }
        }
        Ok(())
    })
}

/// The strict tessellation (a face that would silently drop is reported instead), welded by
/// monstertruck's own filter at its global `TOLERANCE`: it evaluates a seam's end points
/// separately, leaving gaps of ~1e-15 mm that its standard post-process closes.
fn tessellate(solid: &Solid) -> Result<TriMesh, String> {
    let mut polygon = PolygonMesh::default();
    for shell in solid.boundaries() {
        polygon.merge(shell_to_polygon_strict(shell, MESH_CHORD).map_err(|error| error.to_string())?);
    }
    polygon.put_together_same_attrs(TOLERANCE).remove_degenerate_faces().remove_unused_attrs();
    let index = |position: usize| u32::try_from(position).map_err(|_| "malla demasiado grande".to_owned());
    let mut triangles = Vec::new();
    for corners in polygon.faces().triangle_iter() {
        triangles.push([index(corners[0].pos)?, index(corners[1].pos)?, index(corners[2].pos)?]);
    }
    let positions = polygon.positions().iter().map(|point| [point.x, point.y, point.z]).collect();
    Ok(TriMesh { positions, triangles })
}

fn step_text(part: &[Solid]) -> String {
    let compressed: Vec<_> = part.iter().map(Solid::compress).collect();
    let models: StepModels<'_, _, _, _> = compressed.iter().collect();
    CompleteStepDisplay::new(models, StepHeaderDescriptor::default()).to_string()
}
