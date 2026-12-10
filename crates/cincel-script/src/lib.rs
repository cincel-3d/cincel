//! Runs an agent's TypeScript against a session: strip types, execute in a sandbox, record the
//! graph, then hand the declared parts to the session for evaluation and the delta report.

mod bridge;
mod bridge_exact;
#[cfg(feature = "quickjs")]
mod engine;
mod erase;
mod error;
mod hosted;
mod material;
mod strip;
mod suggest;

pub use error::{ErrorKind, ScriptError};
pub use hosted::{HostedRun, LIBRARIES, PRELUDE, PRELUDE_FILE, Recording, SCRIPT_FILE};

#[cfg(feature = "quickjs")]
use cincel_scene::Spec;
#[cfg(feature = "quickjs")]
use cincel_session::Session;

/// The script API as TypeScript declarations: the shortest exact description an agent can read.
pub const API_DECLARATIONS: &str = include_str!("api.d.ts");

/// Runs a script in the built-in QuickJS sandbox.
#[cfg(feature = "quickjs")]
pub fn run_script(session: &mut Session, source: &str) -> Result<String, ScriptError> {
    run_script_with_spec(session, source, &Spec::new())
}

/// Like `run_script`, with a reference spec the script reads through `spec("part")`.
#[cfg(feature = "quickjs")]
pub fn run_script_with_spec(session: &mut Session, source: &str, spec: &Spec) -> Result<String, ScriptError> {
    let run = HostedRun::start(session, source, spec)?;
    let outcome = engine::execute(&run);
    run.finish(session, outcome)
}
