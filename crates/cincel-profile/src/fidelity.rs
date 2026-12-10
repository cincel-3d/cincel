//! Roblox reads no colliders from files; it builds them from each MeshPart's CollisionFidelity.
//! The exact shapes Cincel already knows tell which setting matches the part.

use cincel_scene::{CollisionShape, PartCollider};

/// The cheapest CollisionFidelity that still matches the part's real shape.
pub fn roblox_fidelity(collider: &PartCollider) -> &'static str {
    match collider.shapes.as_slice() {
        // Box fidelity is the mesh's own bounding box, so it fits only a box square to the part.
        [CollisionShape::Box { axes, .. }] if is_axis_aligned(axes) => "Box",
        [
            CollisionShape::Box { .. }
            | CollisionShape::Sphere { .. }
            | CollisionShape::Cylinder { .. }
            | CollisionShape::Convex { .. },
        ] => "Hull",
        _ => "PreciseConvexDecomposition",
    }
}

fn is_axis_aligned(axes: &[[f64; 3]; 3]) -> bool {
    axes.iter().all(|axis| axis.iter().filter(|component| component.abs() > 1e-9).count() == 1)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cube(axes: [[f64; 3]; 3]) -> CollisionShape {
        CollisionShape::Box { center: [0.0; 3], axes, size: [1.0; 3] }
    }

    #[test]
    fn square_boxes_use_box_and_several_pieces_use_decomposition() {
        let square = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];
        let half = std::f64::consts::FRAC_1_SQRT_2;
        let turned = [[half, half, 0.0], [-half, half, 0.0], [0.0, 0.0, 1.0]];
        assert_eq!(roblox_fidelity(&PartCollider { shapes: vec![cube(square)] }), "Box");
        assert_eq!(roblox_fidelity(&PartCollider { shapes: vec![cube(turned)] }), "Hull");
        assert_eq!(
            roblox_fidelity(&PartCollider { shapes: vec![cube(square), cube(turned)] }),
            "PreciseConvexDecomposition"
        );
    }
}
