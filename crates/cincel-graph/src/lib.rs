//! Lazy, hash-consed modeling graph. Every operation is a node; identical expressions share one node,
//! so re-running a script only evaluates what changed, and chains of cuts or fuses collapse into one
//! batched kernel call however the agent wrote them.

mod affine;
mod evaluate;
mod exact;
mod graph;
mod implicit;
mod node;
mod number;
mod sketch_key;

pub use affine::Affine;
pub use evaluate::{CacheStats, EvaluationError, Evaluator};
pub use graph::{Graph, NodeId};
pub use node::{AxisKey, Node, Primitive};
pub use number::{Number, numbers, values};
pub use sketch_key::{OutlineKey, PathKey, SectionKey};
