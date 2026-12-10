//! Solids from implicit surfaces (signed-distance fields), meshed by manifold's marching
//! tetrahedra, which always yields a closed manifold, with every triangle on one named face.

use crate::error::KernelError;
use crate::labels::FaceRole;
use crate::solid::{Solid, require_ok};
use manifold_rust::linalg::Vec3;
use manifold_rust::manifold::Manifold;
use manifold_rust::types::Box as Bounds;

/// The sample grid is stored densely with each axis padded to a power of two; past this many
/// samples meshing needs more than about 64 MB, so the cell size has to grow instead.
const MAX_SAMPLES: u64 = 1 << 23;
/// Crossing vertices are refined onto the true surface to within this share of a cell.
const SURFACE_TOLERANCE_PER_CELL: f64 = 0.01;
const NO_NORMALS: i32 = -1;

/// Samples a grid of `cell` spacing would take over `size` (manifold pads each axis to 2ⁿ ≥ n + 3).
pub fn implicit_samples(size: [f64; 3], cell: f64) -> u64 {
    2 * size.iter().map(|extent| ((extent / cell + 1.0) as u64 + 3).next_power_of_two()).product::<u64>()
}

/// The finest cell the sample limit allows over `size`.
pub fn finest_implicit_cell(size: [f64; 3]) -> f64 {
    let largest = size.iter().copied().fold(0.0, f64::max);
    let mut cell = largest / 1024.0;
    while implicit_samples(size, cell) > MAX_SAMPLES {
        cell *= 1.05;
    }
    cell
}

impl Solid {
    /// Meshes `distance` (negative inside) over the box `min`..`max` with cells of size `cell`, then
    /// merges triangles wherever that moves the surface by less than `max_deviation`.
    pub fn from_implicit(
        operation: &'static str,
        source: &str,
        distance: impl Fn([f64; 3]) -> f64 + Sync,
        min: [f64; 3],
        max: [f64; 3],
        cell: f64,
        max_deviation: f64,
    ) -> Result<Self, KernelError> {
        let size = [0, 1, 2].map(|axis| max[axis] - min[axis]);
        if implicit_samples(size, cell) > MAX_SAMPLES {
            return Err(KernelError::Refused {
                operation,
                message: format!(
                    "{operation}: cell {cell} is too fine for a {:.4}x{:.4}x{:.4} field; use cell >= {:.4}",
                    size[0],
                    size[1],
                    size[2],
                    finest_implicit_cell(size)
                ),
            });
        }
        let bounds = Bounds::from_points(Vec3::new(min[0], min[1], min[2]), Vec3::new(max[0], max[1], max[2]));
        // Manifold's convention is positive inside.
        let inside = |point: Vec3| -distance([point.x, point.y, point.z]);
        let meshed = Manifold::level_set_with_tolerance(inside, bounds, cell, 0.0, cell * SURFACE_TOLERANCE_PER_CELL)
            .simplify(max_deviation);
        require_ok(operation, &meshed)?;
        if meshed.num_tri() == 0 {
            return Err(KernelError::Refused {
                operation,
                message: format!("{operation}: the field encloses nothing"),
            });
        }
        let mesh = meshed.get_mesh_glp::<f64, u32>(NO_NORMALS);
        let stride = mesh.num_prop as usize;
        let positions: Vec<[f64; 3]> =
            mesh.vert_properties.chunks_exact(stride).map(|vertex| [vertex[0], vertex[1], vertex[2]]).collect();
        let triangles: Vec<[u32; 3]> = mesh.tri_verts.as_chunks::<3>().0.to_vec();
        let face_ids = vec![0; triangles.len()];
        let role = FaceRole { role: "surface".into(), smooth: true };
        Solid::from_faces(operation, source, &positions, &triangles, face_ids, &[role])
    }
}
