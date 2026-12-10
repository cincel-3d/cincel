//! Booleans on real printable models (a clean Thingi10K subset): each model against a moved and
//! turned copy of itself, a sphere at its centre and a box through half of it.

use crate::boolean_check::{Tally, check_pair};
use crate::mesh::{TriMesh, read_stl};
use cincel_kernel::{BoxSpec, FaceRole, ImportedFace, Resolution, Solid, SphereSpec, rotate_about, translate};
use std::path::Path;

/// The moved copy shifts by this share of the model's size along a skewed direction and turns.
const SHIFT_SHARE: f64 = 0.13;
const TURN_DEGREES: [f64; 3] = [23.0, 11.0, 37.0];
const SPHERE_SHARE: f64 = 0.4;

pub struct ThingiResult {
    pub models: usize,
    /// Models the kernel refused to import (named, with the reason), so not benchmarked.
    pub refused: Vec<String>,
    pub tally: Tally,
}

pub fn run(directory: &Path) -> Result<ThingiResult, String> {
    let mut files: Vec<_> = std::fs::read_dir(directory)
        .map_err(|error| {
            format!("cannot list {}: {error}; run bench/engine/fetch_thingi10k.py first", directory.display())
        })?
        .filter_map(Result::ok)
        .map(|entry| entry.path())
        .filter(|path| path.extension().is_some_and(|extension| extension == "stl"))
        .collect();
    files.sort();
    let mut result = ThingiResult { models: files.len(), refused: Vec::new(), tally: Tally::default() };
    let resolution = Resolution::default();
    for file in &files {
        let name = file.file_stem().and_then(|stem| stem.to_str()).unwrap_or("?").to_string();
        let model = match read_stl(file).and_then(|mesh| solid_of(&mesh)) {
            Ok(model) => model,
            Err(reason) => {
                result.refused.push(format!("{name}: {reason}"));
                continue;
            }
        };
        for (partner_name, partner) in partners(&model, &resolution)? {
            check_pair(&mut result.tally, &format!("thingi {name} vs {partner_name}"), &model, &partner);
        }
    }
    Ok(result)
}

fn solid_of(mesh: &TriMesh) -> Result<Solid, String> {
    let face = ImportedFace { source: "model".into(), role: FaceRole { role: "surface".into(), smooth: false } };
    Solid::from_labeled_mesh("import", &mesh.positions, &mesh.triangles, &vec![0; mesh.triangles.len()], &[face])
        .map_err(|error| error.to_string())
}

fn partners(model: &Solid, resolution: &Resolution) -> Result<Vec<(&'static str, Solid)>, String> {
    let (low, high) = model.bounds().ok_or("empty model")?;
    let size: [f64; 3] = std::array::from_fn(|axis| high[axis] - low[axis]);
    let centre: [f64; 3] = std::array::from_fn(|axis| (low[axis] + high[axis]) / 2.0);
    let failed = |error: cincel_kernel::KernelError| error.to_string();
    let shift: [f64; 3] = std::array::from_fn(|axis| size[axis] * SHIFT_SHARE * [1.0, 0.7, 0.4][axis]);
    let copy = translate(&rotate_about(model, TURN_DEGREES, centre).map_err(failed)?, shift).map_err(failed)?;
    let radius = SPHERE_SHARE * size.iter().copied().fold(f64::INFINITY, f64::min);
    let sphere =
        translate(&SphereSpec { radius }.build("sphere", resolution).map_err(failed)?, centre).map_err(failed)?;
    // A box over the upper half (plus margin) cuts the model through its middle.
    let slab_size = [size[0] * 1.2, size[1] * 1.2, size[2] * 0.6];
    let slab_centre = [centre[0], centre[1], high[2] - size[2] * 0.2];
    let slab = translate(&BoxSpec { size: slab_size }.build("slab").map_err(failed)?, slab_centre).map_err(failed)?;
    Ok(vec![("its turned copy", copy), ("a sphere", sphere), ("a half slab", slab)])
}
