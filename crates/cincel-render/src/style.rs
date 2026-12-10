//! The preview's colors in one place: background, outlines, highlight fading and overlays (sRGB).

pub(crate) type Srgb = [u8; 3];

/// Light neutral gray: dark outlines and mid-tone parts both stand out against it.
pub(crate) const BACKGROUND: Srgb = [238, 240, 243];
pub(crate) const TILE_GAP: Srgb = [190, 195, 203];

pub(crate) const OUTLINE: Srgb = [28, 32, 40];
pub(crate) const OUTLINE_OPACITY: f32 = 0.92;
/// How far parts faded by a highlight (and their outlines) move toward the background.
pub(crate) const GHOST_FADE: f32 = 0.75;
pub(crate) const FAINT_OUTLINE_FADE: f32 = 0.7;

pub(crate) const TEXT: Srgb = [30, 34, 42];
/// Translucent backdrop that keeps labels legible over the model.
pub(crate) const LABEL_BACKDROP: Srgb = [250, 251, 252];
pub(crate) const LABEL_BACKDROP_OPACITY: f32 = 0.85;

pub(crate) const AXIS_X: Srgb = [214, 45, 38];
pub(crate) const AXIS_Y: Srgb = [22, 150, 72];
pub(crate) const AXIS_Z: Srgb = [38, 90, 228];

/// Opacity of a highlighted part seen through the faded parts that hide it.
pub(crate) const XRAY_OPACITY: f32 = 0.6;
