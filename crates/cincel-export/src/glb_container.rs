//! GLB container framing per the glTF 2.0 "Binary glTF Layout": a 12-byte header, then a JSON chunk
//! padded with spaces and a BIN chunk padded with zeros, both to 4-byte boundaries.

use crate::ExportError;

/// "glTF" read as a little-endian u32.
const GLB_MAGIC: u32 = 0x4654_6C67;
const GLB_VERSION: u32 = 2;
/// "JSON" read as a little-endian u32.
const JSON_CHUNK_TYPE: u32 = 0x4E4F_534A;
/// "BIN\0" read as a little-endian u32.
const BIN_CHUNK_TYPE: u32 = 0x004E_4942;
const HEADER_LENGTH: usize = 12;
const CHUNK_HEADER_LENGTH: usize = 8;
const CHUNK_ALIGNMENT: usize = 4;
/// Trailing spaces keep the JSON chunk valid JSON; the spec mandates them.
const JSON_PADDING: u8 = b' ';
const BIN_PADDING: u8 = 0;

/// Frames a serialized glTF document and its binary buffer as one GLB file.
pub(crate) fn frame_glb(json: &[u8], binary: &[u8]) -> Result<Vec<u8>, ExportError> {
    let json_chunk_length = json.len().next_multiple_of(CHUNK_ALIGNMENT);
    let bin_chunk_length = binary.len().next_multiple_of(CHUNK_ALIGNMENT);
    let total_length = HEADER_LENGTH + CHUNK_HEADER_LENGTH + json_chunk_length + CHUNK_HEADER_LENGTH + bin_chunk_length;

    let mut glb = Vec::with_capacity(total_length);
    glb.extend_from_slice(&GLB_MAGIC.to_le_bytes());
    glb.extend_from_slice(&GLB_VERSION.to_le_bytes());
    glb.extend_from_slice(&length_field("file length", total_length)?.to_le_bytes());
    append_chunk(&mut glb, JSON_CHUNK_TYPE, json, JSON_PADDING)?;
    append_chunk(&mut glb, BIN_CHUNK_TYPE, binary, BIN_PADDING)?;
    Ok(glb)
}

fn append_chunk(glb: &mut Vec<u8>, chunk_type: u32, data: &[u8], padding: u8) -> Result<(), ExportError> {
    let padded_length = data.len().next_multiple_of(CHUNK_ALIGNMENT);
    glb.extend_from_slice(&length_field("chunk length", padded_length)?.to_le_bytes());
    glb.extend_from_slice(&chunk_type.to_le_bytes());
    glb.extend_from_slice(data);
    glb.resize(glb.len() + padded_length - data.len(), padding);
    Ok(())
}

fn length_field(quantity: &'static str, length: usize) -> Result<u32, ExportError> {
    u32::try_from(length).map_err(|_| ExportError::OutputTooLarge { format: "GLB", quantity, value: length })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chunks_are_padded_per_spec() {
        let glb = frame_glb(b"{}", &[9]).expect("tiny GLB fits");
        assert_eq!(glb.len(), 12 + 8 + 4 + 8 + 4);
        assert_eq!(&glb[0..4], b"glTF");
        assert_eq!(u32::from_le_bytes(glb[8..12].try_into().unwrap()) as usize, glb.len());
        assert_eq!(&glb[20..24], b"{}  ");
        assert_eq!(&glb[28..32], b"BIN\0");
        assert_eq!(&glb[32..36], [9, 0, 0, 0]);
    }
}
