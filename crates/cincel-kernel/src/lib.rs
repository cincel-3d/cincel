//! Cincel's geometry kernel: labeled solids on top of manifold-rust. Every triangle remembers which
//! primitive and which named face it came from, through booleans and transforms.

mod boolean;
mod contacts;
mod error;
mod facts;
mod hull;
mod implicit;
mod imported;
mod labels;
mod primitives;
mod resolution;
mod smooth;
mod solid;
mod transform;

pub use boolean::{cut_many, fuse_many, intersect};
pub use contacts::{Contact, contact_between, contact_within};
pub use error::KernelError;
pub use facts::SolidFacts;
pub use hull::{ConvexMesh, convex_hull};
pub use implicit::{finest_implicit_cell, implicit_samples};
pub use imported::ImportedFace;
pub use labels::{FaceRole, LabelTable};
pub use primitives::{Axis, BoxSpec, CylinderSpec, ExtrudeSpec, RevolveSpec, SphereSpec};
pub use resolution::Resolution;
pub use smooth::Creases;
pub use solid::Solid;
pub use transform::{mirror, rotate_about, rotate_degrees, scale, translate};
