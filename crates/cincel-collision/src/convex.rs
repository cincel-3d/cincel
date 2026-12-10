//! Convex pieces from evaluated solids: the hull when the solid is already convex (an intersection
//! of convex shapes, a chamfered block), else an approximate convex decomposition by V-HACD.

use cincel_graph::Affine;
use cincel_kernel::{Solid, convex_hull};
use cincel_scene::{CollisionShape, Material};
use parry3d::math::Vector;
use parry3d::transformation::vhacd::{VHACD, VHACDParameters};

/// A solid counts as convex when its hull adds less than this share of volume: facets of a
/// tessellated curve already leave the true hull a hair larger than the mesh.
const CONVEX_VOLUME_SLACK: f64 = 0.002;
/// V-HACD settings: a 64³ voxel grid and 1% concavity of the bounding box follow a model's
/// recesses without carving every chamfer; the hull count is capped per decomposed solid.
const VOXEL_RESOLUTION: u32 = 64;
const CONCAVITY: f32 = 0.01;
pub(crate) const MAX_HULLS: u32 = 16;

/// `solid` placed by `placement` as one convex hull if it is convex, else as V-HACD hulls.
pub(crate) fn convex_pieces(solid: &Solid, placement: &Affine) -> Vec<CollisionShape> {
    let hull = convex_hull(&placed_points(solid, placement));
    let volume = solid.volume() * placement.determinant().abs();
    if hull.volume - volume <= CONVEX_VOLUME_SLACK * hull.volume {
        return vec![CollisionShape::Convex { positions: hull.positions, triangles: hull.triangles }];
    }
    decomposed(solid, placement, MAX_HULLS)
}

/// The convex hull of `solid` placed by `placement`, whatever its shape.
pub(crate) fn hull_of(solid: &Solid, placement: &Affine) -> CollisionShape {
    let hull = convex_hull(&placed_points(solid, placement));
    CollisionShape::Convex { positions: hull.positions, triangles: hull.triangles }
}

/// V-HACD hulls of `solid`, each re-hulled from the original surface points it covers.
pub(crate) fn decomposed(solid: &Solid, placement: &Affine, max_hulls: u32) -> Vec<CollisionShape> {
    let mesh = solid.to_part("", Material::default()).mesh;
    let points: Vec<Vector> = mesh
        .positions
        .iter()
        .map(|point| {
            let [x, y, z] = placement.apply(*point);
            Vector::new(x as f32, y as f32, z as f32)
        })
        .collect();
    // A mirror turns the triangles inside out; V-HACD voxelizes by flood fill, which does not care.
    let parameters = VHACDParameters {
        resolution: VOXEL_RESOLUTION,
        concavity: CONCAVITY,
        max_convex_hulls: max_hulls,
        ..Default::default()
    };
    let decomposition = VHACD::decompose(&parameters, &points, &mesh.triangles, true);
    decomposition
        .compute_exact_convex_hulls(&points, &mesh.triangles)
        .into_iter()
        .filter_map(|(vertices, _)| {
            let positions: Vec<[f64; 3]> =
                vertices.iter().map(|point| [point.x, point.y, point.z].map(f64::from)).collect();
            let hull = convex_hull(&positions);
            (!hull.triangles.is_empty())
                .then_some(CollisionShape::Convex { positions: hull.positions, triangles: hull.triangles })
        })
        .collect()
}

fn placed_points(solid: &Solid, placement: &Affine) -> Vec<[f64; 3]> {
    solid.vertex_positions().into_iter().map(|point| placement.apply(point)).collect()
}
