//! Stores vertex and index arrays in the binary buffer and describes them to glTF as buffer views
//! and accessors, with the metadata the spec requires (POSITION bounds, view targets).

use crate::binary_buffer::{self, BinaryBuffer};
use gltf_json as json;
use json::accessor::{Accessor, ComponentType, GenericComponentType, Type};
use json::buffer::{Target, View};
use json::validation::{Checked::Valid, USize64};

/// Index 65535 is the u16 primitive-restart value, so u16 indices fit parts of at most 65535 vertices.
const LARGEST_VERTEX_COUNT_FOR_U16_INDICES: usize = u16::MAX as usize;
/// A GLB keeps all its binary data in buffer 0, the BIN chunk.
const GLB_BINARY_BUFFER: u32 = 0;

/// Adds a POSITION accessor; its per-axis min and max are mandatory in glTF 2.0.
pub(crate) fn push_positions(
    root: &mut json::Root,
    buffer: &mut BinaryBuffer,
    positions: &[[f32; 3]],
) -> json::Index<Accessor> {
    let (minimum, maximum) = vec3_bounds(positions);
    let view = push_view(root, buffer, &binary_buffer::float_bytes(positions), Target::ArrayBuffer);
    let mut accessor = accessor(view, positions.len(), ComponentType::F32, Type::Vec3);
    accessor.min = Some(shortest_json_numbers(minimum));
    accessor.max = Some(shortest_json_numbers(maximum));
    root.push(accessor)
}

/// Adds a NORMAL accessor; values must already be unit length.
pub(crate) fn push_normals(
    root: &mut json::Root,
    buffer: &mut BinaryBuffer,
    normals: &[[f32; 3]],
) -> json::Index<Accessor> {
    let view = push_view(root, buffer, &binary_buffer::float_bytes(normals), Target::ArrayBuffer);
    root.push(accessor(view, normals.len(), ComponentType::F32, Type::Vec3))
}

/// Adds a TEXCOORD_0 accessor; v already points down, as glTF wants.
pub(crate) fn push_texture_coordinates(
    root: &mut json::Root,
    buffer: &mut BinaryBuffer,
    coordinates: &[[f32; 2]],
) -> json::Index<Accessor> {
    let view = push_view(root, buffer, &binary_buffer::float_bytes(coordinates), Target::ArrayBuffer);
    root.push(accessor(view, coordinates.len(), ComponentType::F32, Type::Vec2))
}

/// Adds a COLOR_0 accessor of linear RGBA.
pub(crate) fn push_colors(
    root: &mut json::Root,
    buffer: &mut BinaryBuffer,
    colors: &[[f32; 4]],
) -> json::Index<Accessor> {
    let view = push_view(root, buffer, &binary_buffer::float_bytes(colors), Target::ArrayBuffer);
    root.push(accessor(view, colors.len(), ComponentType::F32, Type::Vec4))
}

/// Adds an image's encoded bytes as a buffer view (images take no target).
pub(crate) fn push_image_view(root: &mut json::Root, buffer: &mut BinaryBuffer, bytes: &[u8]) -> json::Index<View> {
    let range = buffer.append(bytes);
    root.push(View {
        buffer: json::Index::new(GLB_BINARY_BUFFER),
        byte_length: USize64::from(range.length),
        byte_offset: Some(USize64::from(range.offset)),
        byte_stride: None,
        name: None,
        target: None,
        extensions: None,
        extras: None,
    })
}

/// Adds a triangle-list index accessor, as u16 when `vertex_count` allows it to halve the size, else u32.
pub(crate) fn push_triangle_indices(
    root: &mut json::Root,
    buffer: &mut BinaryBuffer,
    triangles: &[[u32; 3]],
    vertex_count: usize,
) -> json::Index<Accessor> {
    let (bytes, component_type) = if vertex_count <= LARGEST_VERTEX_COUNT_FOR_U16_INDICES {
        (binary_buffer::u16_index_bytes(triangles), ComponentType::U16)
    } else {
        (binary_buffer::u32_index_bytes(triangles), ComponentType::U32)
    };
    let view = push_view(root, buffer, &bytes, Target::ElementArrayBuffer);
    root.push(accessor(view, triangles.len() * 3, component_type, Type::Scalar))
}

fn push_view(root: &mut json::Root, buffer: &mut BinaryBuffer, bytes: &[u8], target: Target) -> json::Index<View> {
    let range = buffer.append(bytes);
    root.push(View {
        buffer: json::Index::new(GLB_BINARY_BUFFER),
        byte_length: USize64::from(range.length),
        byte_offset: Some(USize64::from(range.offset)),
        byte_stride: None,
        name: None,
        target: Some(Valid(target)),
        extensions: None,
        extras: None,
    })
}

fn accessor(view: json::Index<View>, count: usize, component_type: ComponentType, type_: Type) -> Accessor {
    Accessor {
        buffer_view: Some(view),
        byte_offset: None,
        count: USize64::from(count),
        component_type: Valid(GenericComponentType(component_type)),
        extensions: None,
        extras: None,
        type_: Valid(type_),
        min: None,
        max: None,
        name: None,
        normalized: false,
        sparse: None,
    }
}

/// Per-axis bounds of the stored f32 values, so they match the data bit for bit as validators demand.
fn vec3_bounds(values: &[[f32; 3]]) -> ([f32; 3], [f32; 3]) {
    let mut minimum = [f32::INFINITY; 3];
    let mut maximum = [f32::NEG_INFINITY; 3];
    for value in values {
        for axis in 0..3 {
            minimum[axis] = minimum[axis].min(value[axis]);
            maximum[axis] = maximum[axis].max(value[axis]);
        }
    }
    (minimum, maximum)
}

/// JSON numbers written with the shortest decimal that parses back to the same f32 (`0.001`, not the
/// widened `0.0010000000474974513`), keeping bounds exact for f32 readers and the JSON compact.
fn shortest_json_numbers(values: [f32; 3]) -> json::Value {
    let shortest: Vec<f64> = values
        .iter()
        .map(|value| value.to_string().parse().expect("f32 Display output is a valid f64 literal"))
        .collect();
    json::Value::from(shortest)
}
