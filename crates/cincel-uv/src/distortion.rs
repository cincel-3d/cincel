//! How much a flattened chart stretches its triangles. Each triangle's map from its own plane to
//! the texture is a 2×2 Jacobian; its singular values say how much it stretches (above 1) or
//! squeezes (below 1), and a negative determinant means the triangle flipped over.

use crate::vector::{Vec2, Vec3, flattened, signed_area_2};

#[derive(Clone, Copy)]
pub(crate) struct Distortion {
    /// Area-weighted mean of each triangle's worst stretch or squeeze (1 is perfect).
    pub mean_stretch: f64,
    pub worst_stretch: f64,
    pub has_flips: bool,
}

/// Per-triangle gradient basis: ∇f = Σ f_j·g_j for a function with values f_j at the corners.
pub(crate) fn gradient_basis(flat: [Vec2; 3]) -> Option<([Vec2; 3], f64)> {
    let doubled_area = signed_area_2(flat[0], flat[1], flat[2]);
    if doubled_area <= f64::MIN_POSITIVE {
        return None;
    }
    let basis = std::array::from_fn(|corner| {
        let (next, after) = (flat[(corner + 1) % 3], flat[(corner + 2) % 3]);
        // The edge opposite the corner, turned a quarter turn, over twice the area.
        [-(after[1] - next[1]) / doubled_area, (after[0] - next[0]) / doubled_area]
    });
    Some((basis, doubled_area / 2.0))
}

/// Rows ∇u and ∇v of the map from the triangle's plane to the texture.
pub(crate) fn jacobian(basis: &[Vec2; 3], uvs: [Vec2; 3]) -> [[f64; 2]; 2] {
    let mut rows = [[0.0; 2]; 2];
    for corner in 0..3 {
        for (channel, row) in rows.iter_mut().enumerate() {
            row[0] += uvs[corner][channel] * basis[corner][0];
            row[1] += uvs[corner][channel] * basis[corner][1];
        }
    }
    rows
}

pub(crate) fn measure(positions: &[[Vec3; 3]], uvs: &[[Vec2; 3]]) -> Distortion {
    let (mut weighted, mut total_area, mut worst, mut has_flips) = (0.0, 0.0, 1.0f64, false);
    for (corners, triangle_uvs) in positions.iter().zip(uvs) {
        let Some((basis, area)) = gradient_basis(flattened(*corners)) else { continue };
        let [[a, b], [c, d]] = jacobian(&basis, *triangle_uvs);
        let determinant = a * d - b * c;
        if determinant <= 0.0 {
            has_flips = true;
            continue;
        }
        let trace = a * a + b * b + c * c + d * d;
        let spread = (trace * trace - 4.0 * determinant * determinant).max(0.0).sqrt();
        let (largest, smallest) = (((trace + spread) / 2.0).sqrt(), ((trace - spread) / 2.0).max(0.0).sqrt());
        let stretch = largest.max(1.0 / smallest.max(f64::MIN_POSITIVE));
        weighted += stretch * area;
        total_area += area;
        worst = worst.max(stretch);
    }
    Distortion { mean_stretch: weighted / total_area.max(f64::MIN_POSITIVE), worst_stretch: worst, has_flips }
}
