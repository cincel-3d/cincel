//! Rigid and scaling transforms. Provenance lives in the mesh, so labels carry over unchanged.

use crate::error::{KernelError, require_finite};
use crate::solid::Solid;
use manifold_rust::linalg::Vec3;

fn vector(components: [f64; 3]) -> Vec3 {
    Vec3::new(components[0], components[1], components[2])
}

pub fn translate(solid: &Solid, offset: [f64; 3]) -> Result<Solid, KernelError> {
    for (parameter, value) in ["x", "y", "z"].into_iter().zip(offset) {
        require_finite("move", parameter, value)?;
    }
    Ok(Solid::from_parts(solid.manifold().translate(vector(offset)), solid.labels().clone()))
}

/// Rotates about the world origin: first about X, then Y, then Z (degrees, right-hand rule).
pub fn rotate_degrees(solid: &Solid, angles: [f64; 3]) -> Solid {
    Solid::from_parts(solid.manifold().rotate(angles[0], angles[1], angles[2]), solid.labels().clone())
}

pub fn rotate_about(solid: &Solid, angles: [f64; 3], pivot: [f64; 3]) -> Result<Solid, KernelError> {
    for (parameter, value) in ["x", "y", "z"].into_iter().zip(angles) {
        require_finite("rotate", parameter, value)?;
    }
    let to_origin = translate(solid, pivot.map(|component| -component))?;
    translate(&rotate_degrees(&to_origin, angles), pivot)
}

/// Scales about the world origin. Negative factors mirror; manifold keeps the result outward-facing.
pub fn scale(solid: &Solid, factors: [f64; 3]) -> Result<Solid, KernelError> {
    for (parameter, value) in ["x", "y", "z"].into_iter().zip(factors) {
        if !value.is_finite() || value == 0.0 {
            return Err(KernelError::InvalidParameter {
                operation: "scale",
                parameter,
                value: value.to_string(),
                expected: "a finite non-zero number",
            });
        }
    }
    Ok(Solid::from_parts(solid.manifold().scale(vector(factors)), solid.labels().clone()))
}

/// Mirrors across the plane through the origin with the given normal.
pub fn mirror(solid: &Solid, normal: [f64; 3]) -> Result<Solid, KernelError> {
    if normal.iter().all(|component| *component == 0.0) || normal.iter().any(|component| !component.is_finite()) {
        return Err(KernelError::InvalidParameter {
            operation: "mirror",
            parameter: "normal",
            value: format!("{normal:?}"),
            expected: "a finite non-zero vector",
        });
    }
    Ok(Solid::from_parts(solid.manifold().mirror(vector(normal)), solid.labels().clone()))
}
