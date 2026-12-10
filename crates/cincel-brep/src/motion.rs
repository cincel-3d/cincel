//! Rigid motions, mirroring and uniform scaling of B-rep shapes, matching the mesh kernel's
//! conventions: rotations in degrees, X then Y then Z, about a pivot.

use crate::error::BrepError;
use crate::label::Naming;
use crate::workshop::{BrepShape, UNLIMITED, Workshop};
use arris::math::nalgebra::UnitQuaternion;
use arris::math::{Isometry, Point3, Reflection, Vec3};
use arris::ops::{mirror, scale_body, transform};

fn vector([x, y, z]: [f64; 3]) -> Vec3 {
    Vec3::new(x, y, z)
}

impl Workshop {
    pub fn translated(&mut self, shape: &BrepShape, offset: [f64; 3]) -> Result<BrepShape, BrepError> {
        let motion = Isometry::from_translation(vector(offset));
        self.moved("move", shape, &motion)
    }

    pub fn rotated(&mut self, shape: &BrepShape, degrees: [f64; 3], pivot: [f64; 3]) -> Result<BrepShape, BrepError> {
        let [x, y, z] = degrees.map(f64::to_radians);
        // from_euler_angles(roll, pitch, yaw) is Rz·Ry·Rx: X first, then Y, then Z.
        let turn = UnitQuaternion::from_euler_angles(x, y, z);
        let pivot = vector(pivot);
        let motion = Isometry::new(turn, pivot - turn * pivot);
        self.moved("rotate", shape, &motion)
    }

    /// Mirror across the plane through the origin with this normal.
    pub fn mirrored(&mut self, shape: &BrepShape, normal: [f64; 3]) -> Result<BrepShape, BrepError> {
        let plane = Reflection::new(Point3::origin(), vector(normal)).map_err(|error| BrepError::InvalidParameter {
            operation: "mirror",
            parameter: "normal",
            value: format!("{normal:?} ({error})"),
            expected: "a finite non-zero vector",
        })?;
        let result = mirror(&mut self.model, shape.body, &plane, &UNLIMITED);
        self.finish("mirror", result, &[shape], &Naming::plain())
    }

    /// Exact geometry scales only uniformly; a negative factor mirrors along that axis.
    pub fn scaled(&mut self, shape: &BrepShape, factors: [f64; 3]) -> Result<BrepShape, BrepError> {
        let size = factors[0].abs();
        if factors.iter().any(|factor| (factor.abs() - size).abs() > f64::EPSILON * size.max(1.0)) {
            return Err(BrepError::Unsupported {
                operation: "scale",
                reason: format!(
                    "{factors:?} stretches unevenly, which exact (B-rep) shapes cannot do; give the primitive its final size instead"
                ),
            });
        }
        let result = scale_body(&mut self.model, shape.body, size, &UNLIMITED);
        let mut scaled = self.finish("scale", result, &[shape], &Naming::plain())?;
        for (axis, factor) in factors.iter().enumerate() {
            if *factor < 0.0 {
                let mut normal = [0.0; 3];
                normal[axis] = 1.0;
                scaled = self.mirrored(&scaled, normal)?;
            }
        }
        Ok(scaled)
    }

    fn moved(&mut self, operation: &'static str, shape: &BrepShape, motion: &Isometry) -> Result<BrepShape, BrepError> {
        let result = transform(&mut self.model, shape.body, motion, &UNLIMITED);
        self.finish(operation, result, &[shape], &Naming::plain())
    }
}
