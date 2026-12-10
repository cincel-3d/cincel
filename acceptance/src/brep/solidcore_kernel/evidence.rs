//! What solidcore can say about its own result: the volume integrated on the exact B-rep and
//! its validity checks. It has no face tessellator and no STEP writer, so those are absent.

use crate::brep::kernel::{Evidence, Probe};
use solidcore::geom::attribute::{AttributeStore, ObjectKey};
use solidcore::mass::integrator::properties::{PropertyAttributes, brep_volume};
use solidcore::query::api_queries::brep_is_manifold_solid;
use solidcore::topology::brep::validation::{CheckLevel, check_brep};
use solidcore::topology::integrity;
use solidcore::{Brep, Kernel, SolidError};

/// Relative accuracy asked of solidcore's volume integrator.
/// (1e-9 makes its adaptive integrator give up with SM_ERR on NURBS faces; 1e-7 is the
/// accuracy solidcore's own boolean tests use.)
const VOLUME_ACCURACY: f64 = 1e-7;

pub fn gather(k: &mut Kernel, bodies: &mut [Brep]) -> Evidence {
    Evidence {
        exact_volume: total_volume(k, bodies),
        self_check: self_check(k, bodies),
        mesh: Probe::Unavailable,
        step: Probe::Unavailable,
    }
}

fn total_volume(k: &Kernel, bodies: &mut [Brep]) -> Probe<f64> {
    let store = AttributeStore::default();
    let attributes = PropertyAttributes { store: &store, key_of: &|_| ObjectKey(0) };
    let mut total = 0.0;
    for body in bodies {
        match brep_volume(k, body, VOLUME_ACCURACY, &attributes) {
            Ok(volume) => total += volume,
            Err(error) => return Probe::Failed(error.to_string()),
        }
    }
    Probe::Done(total)
}

/// Link integrity, the manifold-solid predicate and SMLib's full `AssertValid` (level 2).
/// Any failure wins; otherwise a body the full check cannot run on makes the verdict absent.
fn self_check(k: &mut Kernel, bodies: &mut [Brep]) -> Probe<()> {
    let mut verdict = Probe::Done(());
    for body in bodies {
        match check_one(k, body) {
            Probe::Failed(problem) => return Probe::Failed(problem),
            Probe::Unavailable => verdict = Probe::Unavailable,
            Probe::Done(()) => {}
        }
    }
    verdict
}

fn check_one(k: &mut Kernel, body: &mut Brep) -> Probe<()> {
    if let Err(error) = integrity::check(body) {
        return Probe::Failed(format!("integridad: {error}"));
    }
    match brep_is_manifold_solid(body) {
        Ok(true) => {}
        Ok(false) => return Probe::Failed("no es un sólido manifold".to_string()),
        Err(error) => return Probe::Failed(format!("manifold: {error}")),
    }
    let report = match check_brep(k, body, CheckLevel::Level2) {
        Ok(report) => report,
        // Bodies named by their maker's private keys (shell results) cannot be checked
        // through the public API: solidcore refuses with InvalidInput, not a defect found.
        Err(SolidError::InvalidInput { .. }) => return Probe::Unavailable,
        Err(error) => return Probe::Failed(format!("AssertValid: {error}")),
    };
    if report.is_valid() {
        return Probe::Done(());
    }
    let first = report.lines().into_iter().next().unwrap_or_default();
    Probe::Failed(format!("AssertValid ({} fallos): {first}", report.failure_count()))
}
