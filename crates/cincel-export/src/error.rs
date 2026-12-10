//! Export failures. Each variant names the offending part and value so the caller can fix the scene
//! instead of shipping a file that an engine silently rejects.

use std::fmt;

#[derive(Debug, Clone, PartialEq)]
pub enum ExportError {
    /// The scene has no parts, so there is nothing to export.
    EmptyScene,
    /// A part has no triangles; glTF forbids empty accessors and STL facets need geometry.
    EmptyPart { part: String },
    /// A coordinate is NaN, infinite, or too large for the 32-bit floats both formats store.
    NonFiniteCoordinate { part: String, vertex: usize, value: f64 },
    /// A triangle references a vertex that does not exist.
    IndexOutOfRange { part: String, triangle: usize, index: u32, vertex_count: usize },
    /// `triangle_faces` must be empty or hold exactly one entry per triangle.
    FaceListLengthMismatch { part: String, triangle_count: usize, face_entry_count: usize },
    /// A triangle references a face group that does not exist.
    FaceGroupOutOfRange { part: String, triangle: usize, face: u32, face_group_count: usize },
    /// A material factor lies outside 0..=1 (or is NaN).
    MaterialFactorOutOfRange { part: String, factor: &'static str, value: f32 },
    /// The output exceeds a size field of the format (GLB lengths and STL counts are 32-bit).
    OutputTooLarge { format: &'static str, quantity: &'static str, value: usize },
    /// The glTF JSON document could not be serialized.
    JsonSerialization { message: String },
    /// Paint was given for a different number of parts, or per-corner paint for a different
    /// number of triangles, than the scene has.
    PaintLengthMismatch { part: String, what: &'static str, expected: usize, found: usize },
    /// A part's paint points at a texture that does not exist.
    TextureOutOfRange { part: String, texture: usize, texture_count: usize },
    /// A texture's pixel buffer does not hold width × height RGBA pixels.
    TextureSizeMismatch { texture: usize, width: usize, height: usize, bytes: usize },
    /// A texture could not be encoded as PNG.
    TextureEncoding { message: String },
    /// Level-of-detail ratios must be shares of the full mesh, each below the one before.
    InvalidLevelsOfDetail { ratios: Vec<f32> },
    /// Colliders were given for a different number of parts than the scene has.
    ColliderCountMismatch { expected: usize, found: usize },
    /// A moving body uses the part's own triangles, which engines only allow on static bodies.
    ConcaveMovingBody { part: String },
    /// The file unit must be a positive length in meters.
    InvalidFileUnit { meters: f64 },
    /// A primitive must be allowed at least one triangle.
    InvalidTriangleLimit,
    /// A collision shape has a non-finite or non-positive size, or a hull without triangles.
    InvalidCollisionShape { part: String, shape: usize, reason: &'static str },
}

impl fmt::Display for ExportError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyScene => write!(formatter, "the scene has no parts to export"),
            Self::EmptyPart { part } => write!(formatter, "part \"{part}\" has no triangles"),
            Self::NonFiniteCoordinate { part, vertex, value } => write!(
                formatter,
                "vertex {vertex} of part \"{part}\" has coordinate {value}, which is not a finite 32-bit float"
            ),
            Self::IndexOutOfRange { part, triangle, index, vertex_count } => write!(
                formatter,
                "triangle {triangle} of part \"{part}\" references vertex {index}, but the part has {vertex_count} vertices"
            ),
            Self::FaceListLengthMismatch { part, triangle_count, face_entry_count } => write!(
                formatter,
                "part \"{part}\" has {triangle_count} triangles but {face_entry_count} triangle face entries"
            ),
            Self::FaceGroupOutOfRange { part, triangle, face, face_group_count } => write!(
                formatter,
                "triangle {triangle} of part \"{part}\" references face group {face}, but the part has {face_group_count} face groups"
            ),
            Self::MaterialFactorOutOfRange { part, factor, value } => {
                write!(formatter, "material {factor} of part \"{part}\" is {value}, outside the range 0..=1")
            }
            Self::OutputTooLarge { format, quantity, value } => {
                write!(formatter, "{format} {quantity} {value} exceeds the format's 32-bit limit")
            }
            Self::JsonSerialization { message } => {
                write!(formatter, "could not serialize the glTF JSON document: {message}")
            }
            Self::PaintLengthMismatch { part, what, expected, found } => {
                write!(formatter, "paint of \"{part}\" has {found} {what} but the scene needs {expected}")
            }
            Self::TextureOutOfRange { part, texture, texture_count } => {
                write!(formatter, "part \"{part}\" uses texture {texture}, but there are {texture_count} textures")
            }
            Self::TextureSizeMismatch { texture, width, height, bytes } => {
                write!(
                    formatter,
                    "texture {texture} is {width}x{height} but holds {bytes} bytes, not {}",
                    width * height * 4
                )
            }
            Self::InvalidLevelsOfDetail { ratios } => write!(
                formatter,
                "level-of-detail ratios {ratios:?} must each be between 0 and 1 and smaller than the one before, at most {}",
                crate::lod::MAX_LEVELS
            ),
            Self::InvalidFileUnit { meters } => write!(formatter, "file unit of {meters} m is not a positive length"),
            Self::InvalidTriangleLimit => write!(formatter, "the triangle limit per primitive must be at least 1"),
            Self::ColliderCountMismatch { expected, found } => {
                write!(formatter, "colliders were given for {found} parts but the scene has {expected}")
            }
            Self::ConcaveMovingBody { part } => write!(
                formatter,
                "part \"{part}\" uses its own triangles as collider, which engines allow only on static bodies; use hull or pieces"
            ),
            Self::InvalidCollisionShape { part, shape, reason } => {
                write!(formatter, "collision shape {shape} of part \"{part}\" {reason}")
            }
            Self::TextureEncoding { message } => write!(formatter, "could not encode a texture as PNG: {message}"),
        }
    }
}

impl std::error::Error for ExportError {}
