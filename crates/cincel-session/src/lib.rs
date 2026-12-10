//! A modeling session: runs a script's parts through the graph, keeps every version (undo, checkout,
//! labeled checkpoints) and answers with short delta reports instead of full scene dumps.

mod checks;
mod contact_cache;
mod delta;
mod error;
mod format;
mod history;
mod measure;
mod placement;
mod report;
mod session;
mod step_export;
mod warnings;

pub use checks::{Check, CheckKind};
pub use cincel_collision::ColliderKind;
pub use error::SessionError;
pub use history::VersionId;
pub use session::{PartDeclaration, Session, SourceLines};
pub use warnings::Warning;
