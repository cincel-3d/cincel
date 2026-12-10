//! Judges one pair of solids through all three booleans with the independent validator and two
//! volume identities that hold exactly for polyhedra:
//! V(A∪B) + V(A∩B) = V(A) + V(B), and V(A−B) = V(A) − V(A∩B).

use crate::check::inspect;
use crate::mesh::TriMesh;
use cincel_kernel::{Solid, cut_many, fuse_many, intersect};
use cincel_scene::Material;
use std::time::{Duration, Instant};

/// Allowed identity error, relative to V(A) + V(B): floating-point noise only.
const IDENTITY_RELATIVE_TOLERANCE: f64 = 1e-6;

#[derive(Debug, Default)]
pub struct Tally {
    pub operations: usize,
    pub kernel_errors: usize,
    pub invalid_meshes: usize,
    pub identity_errors: usize,
    pub worst_identity_error: f64,
    pub elapsed: Duration,
    /// The first few failures, described for the report.
    pub examples: Vec<String>,
}

const EXAMPLES_KEPT: usize = 5;

impl Tally {
    pub fn failures(&self) -> usize {
        self.kernel_errors + self.invalid_meshes + self.identity_errors
    }

    fn fail(&mut self, case: &str, what: String) {
        if self.examples.len() < EXAMPLES_KEPT {
            self.examples.push(format!("{case}: {what}"));
        }
    }

    pub fn to_json(&self) -> serde_json::Value {
        serde_json::json!({
            "operations": self.operations,
            "failures": self.failures(),
            "kernel_errors": self.kernel_errors,
            "invalid_meshes": self.invalid_meshes,
            "identity_errors": self.identity_errors,
            "worst_identity_error": self.worst_identity_error,
            "seconds": self.elapsed.as_secs_f64(),
            "examples": self.examples,
        })
    }
}

pub fn mesh_of(solid: &Solid) -> TriMesh {
    let part = solid.to_part("bench", Material::default());
    TriMesh { positions: part.mesh.positions, triangles: part.mesh.triangles }
}

/// Volume of a result by the independent validator; `None` (and a tallied failure) if the result
/// is not a valid solid. An empty result is valid with volume zero.
fn judged_volume(tally: &mut Tally, case: &str, operation: &str, result: &Solid) -> Option<f64> {
    if result.is_empty() {
        return Some(0.0);
    }
    let report = inspect(&mesh_of(result));
    if report.is_valid_solid() {
        return Some(report.volume);
    }
    tally.invalid_meshes += 1;
    let (open, bad, touching) = (report.open_edges, report.bad_edges, report.touching_edges);
    tally.fail(
        case,
        format!("{operation}: {open} open, {bad} bad and {touching} non-manifold edges, volume {:.3e}", report.volume),
    );
    None
}

pub fn check_pair(tally: &mut Tally, case: &str, first: &Solid, second: &Solid) {
    let (first_volume, second_volume) = (inspect(&mesh_of(first)).volume, inspect(&mesh_of(second)).volume);
    let started = Instant::now();
    let results = [
        ("fuse", fuse_many(&[first.clone(), second.clone()])),
        ("cut", cut_many(first, std::slice::from_ref(second))),
        ("intersect", intersect(first, second)),
    ];
    tally.elapsed += started.elapsed();
    tally.operations += results.len();
    let mut volumes = [0.0; 3];
    for (slot, (operation, result)) in results.iter().enumerate() {
        let volume = match result {
            Ok(solid) => judged_volume(tally, case, operation, solid),
            Err(error) => {
                tally.kernel_errors += 1;
                tally.fail(case, format!("{operation}: {error}"));
                None
            }
        };
        let Some(volume) = volume else { return };
        volumes[slot] = volume;
    }
    let [fused, cut, common] = volumes;
    let scale = first_volume + second_volume;
    let error = ((fused + common - scale).abs()).max((cut - (first_volume - common)).abs()) / scale;
    tally.worst_identity_error = tally.worst_identity_error.max(error);
    if error > IDENTITY_RELATIVE_TOLERANCE {
        tally.identity_errors += 1;
        tally.fail(case, format!("volume identity off by {error:.2e} of V(A)+V(B)"));
    }
}
