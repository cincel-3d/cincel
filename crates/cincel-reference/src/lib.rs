//! Reference art for Cincel: separate the drawing from its background, find the views on a sheet,
//! calibrate pixels to model units, name places with a grid, and compare a model's silhouettes
//! against the art with numbers the agent can act on.

pub mod align;
pub mod art_lines;
pub mod art_pick;
pub mod art_regions;
pub mod calibration;
pub mod canvas;
pub mod compare;
pub mod components;
pub mod distance;
pub mod gap_closing;
pub mod grid;
pub mod line_compare;
pub mod mask;
pub mod metrics;
pub mod part_color;
pub mod part_compare;
pub mod part_spec;
pub mod pick_masks;
pub mod picture;
pub mod plane;
pub mod regions;
pub mod ruler;
pub mod seeded_split;
pub mod segment;
pub mod sheet;
pub mod source;
pub mod thin;
pub mod zones;
