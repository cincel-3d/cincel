//! Errors of the renderer. Every variant carries the offending value so the caller (often an AI
//! agent) can fix its request without guessing.

use std::fmt;

#[derive(Debug, Clone, PartialEq)]
pub enum RenderError {
    NoViews,
    TooManyViews {
        count: usize,
        maximum: usize,
    },
    ViewSizeOutOfRange {
        size_px: u32,
        minimum: u32,
        maximum: u32,
    },
    InvalidMargin {
        margin_fraction: f32,
        maximum: f32,
    },
    InvalidPixelsPerUnit {
        pixels_per_unit: f64,
    },
    InvalidCenter {
        center: [f64; 3],
    },
    UnknownHighlightPart {
        name: String,
        available: Vec<String>,
    },
    TooManyParts {
        count: usize,
        maximum: usize,
    },
    NonFinitePosition {
        part: String,
        vertex: usize,
        position: [f64; 3],
    },
    TriangleIndexOutOfRange {
        part: String,
        triangle: usize,
        index: u32,
        vertex_count: usize,
    },
    /// `Framing::Fit` needs geometry to frame.
    NothingToFit,
    ImageBufferMismatch {
        width: u32,
        height: u32,
        rgba_len: usize,
    },
    PngEncoding {
        reason: String,
    },
    /// A drawing helper of [`crate::annotate`] got an unusable argument.
    InvalidAnnotation {
        parameter: &'static str,
        value: String,
        expected: &'static str,
    },
}

impl fmt::Display for RenderError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NoViews => write!(formatter, "no views requested; ask for at least one view"),
            Self::TooManyViews { count, maximum } => {
                write!(formatter, "{count} views requested; at most {maximum} fit in one image")
            }
            Self::ViewSizeOutOfRange { size_px, minimum, maximum } => {
                write!(formatter, "view size {size_px} px is outside {minimum}..={maximum} px")
            }
            Self::InvalidMargin { margin_fraction, maximum } => {
                write!(formatter, "fit margin {margin_fraction} must be a finite fraction in 0..{maximum}")
            }
            Self::InvalidPixelsPerUnit { pixels_per_unit } => {
                write!(formatter, "calibrated pixels_per_unit {pixels_per_unit} must be finite and greater than 0")
            }
            Self::InvalidCenter { center } => {
                write!(formatter, "calibrated center {center:?} must have finite coordinates")
            }
            Self::UnknownHighlightPart { name, available } => {
                write!(formatter, "highlight_part \"{name}\" names no part; parts are: {}", available.join(", "))
            }
            Self::TooManyParts { count, maximum } => {
                write!(formatter, "scene has {count} parts; the renderer supports at most {maximum}")
            }
            Self::NonFinitePosition { part, vertex, position } => {
                write!(formatter, "part \"{part}\" vertex {vertex} has a non-finite position {position:?}")
            }
            Self::TriangleIndexOutOfRange { part, triangle, index, vertex_count } => write!(
                formatter,
                "part \"{part}\" triangle {triangle} uses vertex {index}, but the part has only \
                 {vertex_count} vertices"
            ),
            Self::NothingToFit => {
                write!(formatter, "Framing::Fit needs geometry, but the scene has no vertices")
            }
            Self::ImageBufferMismatch { width, height, rgba_len } => write!(
                formatter,
                "image is {width}x{height} px, so rgba needs {} bytes, but it has {rgba_len}",
                u64::from(*width) * u64::from(*height) * 4
            ),
            Self::PngEncoding { reason } => write!(formatter, "PNG encoding failed: {reason}"),
            Self::InvalidAnnotation { parameter, value, expected } => {
                write!(formatter, "annotation {parameter} = {value} is invalid; expected {expected}")
            }
        }
    }
}

impl std::error::Error for RenderError {}
