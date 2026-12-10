//! The contract between the suite runner and each B-rep kernel adapter: build a case, then
//! hand over the evidence the runner judges independently.

use super::cases::CaseId;
use crate::mesh_check::TriMesh;

/// Largest distance (mm) a tessellation may stray from the exact surface; every adapter meshes
/// to it so the mesh-versus-B-rep volume comparison means the same thing for every kernel.
pub const MESH_CHORD: f64 = 0.005;

/// Why a kernel produced no part for a case.
#[derive(Debug, Clone)]
pub enum Failure {
    /// The kernel has no public operation for this case.
    Unavailable(String),
    /// The kernel declined with a typed error naming the problem.
    Refused(String),
    /// The kernel failed in a way that is not a deliberate refusal (internal fault, bad output).
    Error(String),
}

/// An optional measurement a kernel may or may not be able to provide.
#[derive(Debug, Clone)]
pub enum Probe<T> {
    Done(T),
    /// The kernel offers no way to obtain it.
    Unavailable,
    /// The kernel tried and failed; the text says how.
    Failed(String),
}

/// What the runner needs from a built part to judge it.
pub struct Evidence {
    /// Volume integrated on the exact B-rep geometry by the kernel itself.
    pub exact_volume: Probe<f64>,
    /// The kernel's own validity checker: `Done(())` when it reports no problem.
    pub self_check: Probe<()>,
    /// Watertight tessellation of the part, one mesh per body: the halves of a split share a
    /// cap, so welding them into one mesh would make it non-manifold by construction.
    pub mesh: Probe<Vec<TriMesh>>,
    /// The part as a STEP AP214 file.
    pub step: Probe<String>,
}

/// One kernel under test. `build` is timed; `evidence` is not.
pub trait BrepKernel: Copy + Send + 'static {
    type Part;

    /// Short name printed in the table and used for its output folder.
    fn name(self) -> &'static str;

    fn build(self, case: CaseId) -> Result<Self::Part, Failure>;

    fn evidence(self, part: &Self::Part) -> Evidence;
}
