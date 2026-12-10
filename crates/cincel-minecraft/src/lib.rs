//! Minecraft models from Cincel parts: the graph's boxes become model elements (Java block/item
//! JSON, Bedrock geometry, Blockbench project) with pixel textures.

mod atlas;
mod bedrock;
mod blockbench;
mod cuboid;
mod element;
mod extract;
mod face;
mod java;
mod model;
mod numbers;
mod texture_png;
mod version;

pub use bedrock::bedrock_geometry;
pub use blockbench::blockbench_project;
pub use cuboid::Cuboid;
pub use element::{Axis, Element, Refusal, Rotation, element, to_block_space};
pub use extract::{Extraction, Misfit, PlacedBox, extract};
pub use face::Direction;
pub use java::{item_definition, java_model};
pub use model::{Model, ModelElement, ModelFace, Painter, PartElements, build};
pub use texture_png::texture_png;
pub use version::{TurnSupport, turn_support};

/// Block space reaches one block past each side: elements must stay within -16..32 pixels.
pub const BLOCK_SPACE: (f64, f64) = (-16.0, 32.0);
