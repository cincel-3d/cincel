//! Plain indexed triangle meshes read from STL, the common currency between every tool the
//! benchmark compares. Reading welds identical corner positions back into shared vertices.

use std::collections::HashMap;
use std::path::Path;

const BINARY_HEADER_BYTES: usize = 80;
const BINARY_RECORD_BYTES: usize = 50;

#[derive(Debug, Clone, Default)]
pub struct TriMesh {
    pub positions: Vec<[f64; 3]>,
    pub triangles: Vec<[u32; 3]>,
}

impl TriMesh {
    /// Adds another mesh's triangles; several STL files of one answer become one mesh.
    pub fn append(&mut self, other: &TriMesh) {
        let offset = self.positions.len() as u32;
        self.positions.extend_from_slice(&other.positions);
        self.triangles.extend(other.triangles.iter().map(|triangle| triangle.map(|index| index + offset)));
    }

    pub fn bounds(&self) -> Option<([f64; 3], [f64; 3])> {
        let mut corners = self.triangles.iter().flatten().map(|&index| self.positions[index as usize]);
        let first = corners.next()?;
        Some(corners.fold((first, first), |(low, high), point| {
            ([0, 1, 2].map(|axis| low[axis].min(point[axis])), [0, 1, 2].map(|axis| high[axis].max(point[axis])))
        }))
    }

    pub fn corners(&self, triangle: usize) -> [[f64; 3]; 3] {
        self.triangles[triangle].map(|index| self.positions[index as usize])
    }
}

/// Reads a binary or ASCII STL.
pub fn read_stl(path: &Path) -> Result<TriMesh, String> {
    let bytes = std::fs::read(path).map_err(|error| format!("cannot read {}: {error}", path.display()))?;
    let corners = if is_binary_stl(&bytes) { binary_corners(&bytes) } else { ascii_corners(&bytes, path)? };
    Ok(weld(&corners))
}

/// Each part of an answer with its name: one per `.stl` in a directory (named after the file),
/// or the single file itself.
pub fn read_parts(path: &Path) -> Result<Vec<(String, TriMesh)>, String> {
    let name_of = |file: &Path| file.file_stem().map(|stem| stem.to_string_lossy().into_owned()).unwrap_or_default();
    if !path.is_dir() {
        return Ok(vec![(name_of(path), read_stl(path)?)]);
    }
    let mut files: Vec<_> = std::fs::read_dir(path)
        .map_err(|error| format!("cannot list {}: {error}", path.display()))?
        .filter_map(Result::ok)
        .map(|entry| entry.path())
        .filter(|file| file.extension().is_some_and(|extension| extension.eq_ignore_ascii_case("stl")))
        .collect();
    files.sort();
    if files.is_empty() {
        return Err(format!("no .stl files in {}", path.display()));
    }
    files.iter().map(|file| Ok((name_of(file), read_stl(file)?))).collect()
}

/// A binary STL's size is fixed by its triangle count; ASCII files rarely match that by chance.
fn is_binary_stl(bytes: &[u8]) -> bool {
    if bytes.len() < BINARY_HEADER_BYTES + 4 {
        return false;
    }
    let count = u32::from_le_bytes(bytes[80..84].try_into().expect("four bytes")) as usize;
    bytes.len() == BINARY_HEADER_BYTES + 4 + count * BINARY_RECORD_BYTES
}

fn binary_corners(bytes: &[u8]) -> Vec<[[f64; 3]; 3]> {
    bytes[BINARY_HEADER_BYTES + 4..]
        .as_chunks::<BINARY_RECORD_BYTES>()
        .0
        .iter()
        .map(|record| {
            let float =
                |offset: usize| f32::from_le_bytes(record[offset..offset + 4].try_into().expect("four bytes")) as f64;
            // Each record: normal (12 bytes), three corners (36 bytes), attribute (2 bytes).
            [0, 1, 2].map(|corner| [0, 1, 2].map(|axis| float(12 + corner * 12 + axis * 4)))
        })
        .collect()
}

fn ascii_corners(bytes: &[u8], path: &Path) -> Result<Vec<[[f64; 3]; 3]>, String> {
    let text = std::str::from_utf8(bytes).map_err(|_| format!("{} is neither binary nor text STL", path.display()))?;
    let mut points = Vec::new();
    for line in text.lines() {
        let mut words = line.split_whitespace();
        if words.next() != Some("vertex") {
            continue;
        }
        let values: Vec<f64> = words
            .map(|word| word.parse::<f64>())
            .collect::<Result<_, _>>()
            .map_err(|error| format!("{}: bad vertex `{line}`: {error}", path.display()))?;
        let [x, y, z] = values[..] else { return Err(format!("{}: vertex needs 3 numbers: `{line}`", path.display())) };
        points.push([x, y, z]);
    }
    if points.len() % 3 != 0 {
        return Err(format!("{}: {} vertices is not whole triangles", path.display(), points.len()));
    }
    Ok(points.as_chunks::<3>().0.to_vec())
}

fn weld(corners: &[[[f64; 3]; 3]]) -> TriMesh {
    let mut index_of: HashMap<[u64; 3], u32> = HashMap::new();
    let mut mesh = TriMesh::default();
    for triangle in corners {
        let indices = triangle.map(|point| {
            *index_of.entry(point.map(f64::to_bits)).or_insert_with(|| {
                mesh.positions.push(point);
                (mesh.positions.len() - 1) as u32
            })
        });
        // A triangle that collapsed when its corners were rounded to f32 has no area to grade.
        if indices[0] != indices[1] && indices[1] != indices[2] && indices[0] != indices[2] {
            mesh.triangles.push(indices);
        }
    }
    mesh
}
