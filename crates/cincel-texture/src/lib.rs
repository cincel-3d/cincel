//! Paint for game export, from what Cincel already knows: part colors packed into a palette, or
//! the reference art projected onto the model (into a texture, or into vertex colors). Everything
//! is computed from the scene and the art; nothing is downloaded or learned.

mod art_view;
mod bake;
mod bleed;
mod depth;
mod palette;
mod projector;
mod surface;
mod tally;
mod vertex_colors;

pub use art_view::ArtView;
pub use bake::{Baked, auto_resolution, bake};
pub use palette::palette;
pub use projector::{Projector, Source};
pub use tally::Tally;
pub use vertex_colors::vertex_colors;
