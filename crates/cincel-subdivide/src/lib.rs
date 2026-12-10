//! Catmull–Clark subdivision with sharp creases (the rules of Hoppe et al. and DeRose et al.):
//! a coarse polygon cage becomes a smooth surface inside it, while chosen edges stay crisp.

mod catmull_clark;
mod limit;
mod mesh;
mod quads;

pub use catmull_clark::{chord_error, subdivide_once};
pub use limit::to_limit_surface;
pub use mesh::{EdgeKey, PolygonMesh, edge_key};
pub use quads::from_triangles;
