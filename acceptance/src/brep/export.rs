//! Writes each built part to disk: the kernel's STEP text, and a binary STL of the mesh the
//! validator judged, for later checks with an independent reader.

use super::kernel::Probe;
use crate::mesh_check::TriMesh;
use std::fs;
use std::path::{Path, PathBuf};

const STL_HEADER_BYTES: usize = 80;
const STL_HEADER: &[u8] = b"Cincel phase-0 B-rep acceptance";

/// The folders one kernel's files go to.
#[derive(Debug, Clone)]
pub struct OutputDirs {
    step: PathBuf,
    stl: PathBuf,
}

impl OutputDirs {
    /// `root/step` and `root/stl`: the kernel under decision writes at the top level.
    pub fn primary(root: &Path) -> Self {
        Self { step: root.join("step"), stl: root.join("stl") }
    }

    /// `root/step/<kernel>` and `root/stl/<kernel>` for the alternatives.
    pub fn for_kernel(root: &Path, kernel: &str) -> Self {
        Self { step: root.join("step").join(kernel), stl: root.join("stl").join(kernel) }
    }
}

pub fn write_step(output: &OutputDirs, slug: &str, step: Probe<String>) -> Probe<PathBuf> {
    match step {
        Probe::Done(text) => write_file(&output.step, &format!("{slug}.step"), text.as_bytes()),
        Probe::Unavailable => Probe::Unavailable,
        Probe::Failed(reason) => Probe::Failed(reason),
    }
}

pub fn write_stl(output: &OutputDirs, slug: &str, mesh: &Probe<TriMesh>) -> Probe<PathBuf> {
    match mesh {
        Probe::Done(mesh) => write_file(&output.stl, &format!("{slug}.stl"), &binary_stl(mesh)),
        Probe::Unavailable => Probe::Unavailable,
        Probe::Failed(reason) => Probe::Failed(reason.clone()),
    }
}

fn write_file(folder: &Path, name: &str, bytes: &[u8]) -> Probe<PathBuf> {
    let path = folder.join(name);
    let written = fs::create_dir_all(folder).and_then(|()| fs::write(&path, bytes));
    match written {
        Ok(()) => Probe::Done(path),
        Err(error) => Probe::Failed(format!("no se pudo escribir {}: {error}", path.display())),
    }
}

fn binary_stl(mesh: &TriMesh) -> Vec<u8> {
    let mut bytes = vec![0_u8; STL_HEADER_BYTES];
    bytes[..STL_HEADER.len()].copy_from_slice(STL_HEADER);
    bytes.extend_from_slice(&(mesh.triangles.len() as u32).to_le_bytes());
    for triangle in &mesh.triangles {
        let [a, b, c] = triangle.map(|index| mesh.positions[index as usize]);
        for value in unit_normal(a, b, c).into_iter().chain(a).chain(b).chain(c) {
            bytes.extend_from_slice(&(value as f32).to_le_bytes());
        }
        bytes.extend_from_slice(&0_u16.to_le_bytes());
    }
    bytes
}

fn unit_normal(a: [f64; 3], b: [f64; 3], c: [f64; 3]) -> [f64; 3] {
    let (u, v) = ([b[0] - a[0], b[1] - a[1], b[2] - a[2]], [c[0] - a[0], c[1] - a[1], c[2] - a[2]]);
    let normal = [u[1] * v[2] - u[2] * v[1], u[2] * v[0] - u[0] * v[2], u[0] * v[1] - u[1] * v[0]];
    let length = normal.iter().map(|component| component * component).sum::<f64>().sqrt();
    if length == 0.0 { [0.0; 3] } else { normal.map(|component| component / length) }
}
