//! The single binary buffer of a GLB: typed arrays stored little-endian at aligned offsets, so every
//! buffer view can be read in place by importers.

/// glTF requires accessor offsets to be multiples of their component size; 4 covers f32, u32 and u16.
const VIEW_ALIGNMENT: usize = 4;

/// Bytes of all buffer views, in append order.
#[derive(Debug, Default)]
pub(crate) struct BinaryBuffer {
    bytes: Vec<u8>,
}

/// Where an appended array landed inside the buffer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct ByteRange {
    pub offset: usize,
    pub length: usize,
}

impl BinaryBuffer {
    /// Appends `data` at the next aligned offset; the gap before it is zero-filled.
    pub fn append(&mut self, data: &[u8]) -> ByteRange {
        self.pad_to_alignment();
        let offset = self.bytes.len();
        self.bytes.extend_from_slice(data);
        ByteRange { offset, length: data.len() }
    }

    /// The finished buffer, padded so its length is aligned like every view.
    pub fn into_bytes(mut self) -> Vec<u8> {
        self.pad_to_alignment();
        self.bytes
    }

    fn pad_to_alignment(&mut self) {
        let aligned_length = self.bytes.len().next_multiple_of(VIEW_ALIGNMENT);
        self.bytes.resize(aligned_length, 0);
    }
}

pub(crate) fn float_bytes<const N: usize>(values: &[[f32; N]]) -> Vec<u8> {
    values.iter().flatten().flat_map(|component| component.to_le_bytes()).collect()
}

pub(crate) fn u16_index_bytes(triangles: &[[u32; 3]]) -> Vec<u8> {
    // Callers only choose u16 when every index fits, so the narrowing cast cannot truncate.
    triangles.iter().flatten().flat_map(|&index| (index as u16).to_le_bytes()).collect()
}

pub(crate) fn u32_index_bytes(triangles: &[[u32; 3]]) -> Vec<u8> {
    triangles.iter().flatten().flat_map(|index| index.to_le_bytes()).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn views_start_aligned_and_buffer_ends_aligned() {
        let mut buffer = BinaryBuffer::default();
        let first = buffer.append(&[1, 2, 3, 4, 5, 6]);
        let second = buffer.append(&[7]);
        assert_eq!(first, ByteRange { offset: 0, length: 6 });
        assert_eq!(second, ByteRange { offset: 8, length: 1 });
        assert_eq!(buffer.into_bytes(), [1, 2, 3, 4, 5, 6, 0, 0, 7, 0, 0, 0]);
    }

    #[test]
    fn indices_are_little_endian() {
        assert_eq!(u16_index_bytes(&[[1, 2, 256]]), [1, 0, 2, 0, 0, 1]);
        assert_eq!(u32_index_bytes(&[[1, 0, 0]])[..4], [1, 0, 0, 0]);
    }
}
