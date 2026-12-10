//! Moving a whole scene, colliders included, so that a chosen point becomes the file's origin:
//! game engines place an asset by its origin, and a prop should stand on it.

use crate::Scene;
use crate::collider::{CollisionShape, SceneColliders};

impl Scene {
    /// The middle of the bottom face of [`Scene::bounds`]: where a prop touches the ground.
    pub fn base_center(&self) -> Option<[f64; 3]> {
        let (low, high) = self.bounds()?;
        Some([(low[0] + high[0]) / 2.0, (low[1] + high[1]) / 2.0, low[2]])
    }

    /// The scene moved by `offset`.
    pub fn shifted(&self, offset: [f64; 3]) -> Scene {
        let mut moved = self.clone();
        for part in &mut moved.parts {
            part.mesh.positions.iter_mut().for_each(|point| *point = add(*point, offset));
        }
        moved
    }
}

impl SceneColliders {
    /// The colliders moved by `offset`, to stay on a scene moved by [`Scene::shifted`].
    pub fn shifted(&self, offset: [f64; 3]) -> SceneColliders {
        let mut moved = self.clone();
        for shape in moved.parts.iter_mut().flat_map(|part| part.shapes.iter_mut()) {
            match shape {
                CollisionShape::Box { center, .. }
                | CollisionShape::Sphere { center, .. }
                | CollisionShape::Cylinder { center, .. } => {
                    *center = add(*center, offset);
                }
                CollisionShape::Convex { positions, .. } => {
                    positions.iter_mut().for_each(|point| *point = add(*point, offset))
                }
                CollisionShape::PartMesh => {}
            }
        }
        moved
    }
}

fn add(point: [f64; 3], offset: [f64; 3]) -> [f64; 3] {
    [0, 1, 2].map(|axis| point[axis] + offset[axis])
}
