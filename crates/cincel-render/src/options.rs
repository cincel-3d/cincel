//! What to render: views, tile size, framing, overlays and an optional highlighted part.

use crate::view::View;

/// How scene units map to pixels.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Framing {
    /// Frame the whole scene around its bounding-box center, leaving `margin_fraction` of the tile
    /// size free on each side. All axis-aligned views of one render share the same scale, so their
    /// sizes compare directly; the isometric view is fitted on its own (its scale is reported in
    /// [`crate::RenderedView::pixels_per_unit`]).
    Fit { margin_fraction: f32 },
    /// Fixed scale and center, identical for every view (isometric included), for pixel-exact
    /// overlays on reference art. `center` projects to the tile's geometric center, the pixel
    /// coordinate (size/2, size/2), where pixel (i, j) covers [i, i+1) × [j, j+1).
    Calibrated { pixels_per_unit: f64, center: [f64; 3] },
}

/// Annotations drawn on top of each view. They change `rgba` only, never part ids or depth.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Overlays {
    /// X red, Y green, Z blue triad in the lower-right corner.
    pub axes: bool,
    /// Round-length bar (1, 2 or 5 × 10ⁿ scene units) in the lower-left corner. Never drawn on
    /// the isometric view, whose axes are foreshortened.
    pub scale_bar: bool,
    /// View name in the upper-left corner, such as "FRONT -Y".
    pub view_label: bool,
    /// Each part's name at its projected bounding-box center.
    pub part_labels: bool,
}

impl Default for Overlays {
    fn default() -> Self {
        Self { axes: true, scale_bar: true, view_label: true, part_labels: false }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct RenderOptions {
    /// Views in tile order; 4 views tile 2×2, any other count tiles in one row.
    pub views: Vec<View>,
    /// Side of each square view tile in pixels.
    pub view_size_px: u32,
    pub framing: Framing,
    pub overlays: Overlays,
    /// Draw this part normally and fade every other part, to show where it sits in the assembly.
    pub highlight_part: Option<String>,
}

/// Default fit margin: room for the corner overlays without wasting the tile.
const DEFAULT_MARGIN_FRACTION: f32 = 0.1;
const DEFAULT_VIEW_SIZE_PX: u32 = 384;

impl Default for RenderOptions {
    fn default() -> Self {
        Self {
            views: vec![View::Front, View::Right, View::Top, View::Iso],
            view_size_px: DEFAULT_VIEW_SIZE_PX,
            framing: Framing::Fit { margin_fraction: DEFAULT_MARGIN_FRACTION },
            overlays: Overlays::default(),
            highlight_part: None,
        }
    }
}
