//! Exporters from an evaluated Cincel scene to interchange files: GLB for game engines and binary STL
//! for 3D printing. Each format converts axes and units itself; the scene stays Z up in scene units.

mod binary_buffer;
mod color;
mod error;
mod glb;
mod glb_container;
mod gltf_accessors;
mod gltf_axes;
mod gltf_document;
mod gltf_images;
mod gltf_materials;
mod gltf_physics;
mod lod;
mod part_primitive;
mod primitive_subset;
mod split;
mod stl;
mod validation;

pub use error::ExportError;
pub use glb::{Glb, GlbOptions, write_glb};
pub use stl::write_stl;

/// Version written into file headers so an asset can be traced back to the exporter that made it.
const CINCEL_VERSION: &str = env!("CARGO_PKG_VERSION");
