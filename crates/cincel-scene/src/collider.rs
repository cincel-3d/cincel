//! Collision shapes of a scene, in scene units and axes (Z up), for exporters to write in each
//! engine's own form. Plain data: deriving them from the model is cincel-collision's job.

/// How the engine should move the parts' bodies.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum BodyMotion {
    /// Never moves (walls, props): every shape kind works.
    #[default]
    Static,
    /// Moved by scripts or animation, pushes others but does not react.
    Kinematic,
    /// Simulated: falls and tumbles. Engines need convex shapes for it.
    Dynamic,
}

/// One collision shape. `axes` are the shape's local X, Y, Z directions (unit, right-handed) in the
/// scene; boxes and cylinders are centered on `center`, cylinders run along local Z from the
/// `radius_bottom` end to the `radius_top` end.
#[derive(Debug, Clone, PartialEq)]
pub enum CollisionShape {
    Box {
        center: [f64; 3],
        axes: [[f64; 3]; 3],
        size: [f64; 3],
    },
    Sphere {
        center: [f64; 3],
        radius: f64,
    },
    Cylinder {
        center: [f64; 3],
        axes: [[f64; 3]; 3],
        radius_bottom: f64,
        radius_top: f64,
        height: f64,
    },
    /// A closed convex mesh.
    Convex {
        positions: Vec<[f64; 3]>,
        triangles: Vec<[u32; 3]>,
    },
    /// The part's own triangles, exact but only for static bodies.
    PartMesh,
}

/// Every shape of one part, combined by the engine into one body.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct PartCollider {
    pub shapes: Vec<CollisionShape>,
}

/// Colliders for a whole scene, part for part.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct SceneColliders {
    pub motion: BodyMotion,
    pub parts: Vec<PartCollider>,
}
