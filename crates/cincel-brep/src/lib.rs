//! Cincel's exact geometry: B-rep shapes on the arris kernel for what meshes cannot do well —
//! fillets, chamfers, shells, sweeps, lofts and STEP — with every face keeping its script name.

mod boolean;
mod error;
mod finish;
mod label;
mod mesh;
mod motion;
mod path;
mod primitive;
mod select;
mod sketch;
mod spline;
mod step;
mod sweep;
mod workshop;

pub use error::BrepError;
pub use label::FaceLabel;
pub use mesh::{LabelGroup, LabeledMesh};
pub use path::PathSpec;
pub use primitive::CylinderAxis;
pub use step::{StepPart, StepUnit};
pub use sweep::{Outline, Section};
pub use workshop::{BrepShape, Workshop};
