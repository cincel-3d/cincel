//! Picks edges and faces of a solidcore body by where they lie, since its ids are its own.

use super::{Built, failure};
use crate::brep::kernel::Failure;
use solidcore::math::Point3;
use solidcore::{Brep, EdgeId, FaceId, Kernel};

/// Distance within which a sampled point counts as lying on a target (mm).
pub const ON_TOLERANCE: f64 = 1e-6;

/// Every edge whose start, middle and end points all satisfy `lies_on`; exactly `count` of them.
pub fn edges(
    k: &Kernel,
    body: &Brep,
    count: usize,
    what: &str,
    lies_on: impl Fn(Point3) -> bool,
) -> Built<Vec<EdgeId>> {
    let mut found = Vec::new();
    for (id, edge) in body.edges().iter() {
        let Some(curve) = edge.curve.as_ref() else {
            continue;
        };
        let interval = &edge.interval;
        let mut all_on = true;
        for parameter in [interval.min(), interval.mid(), interval.max()] {
            all_on &= lies_on(curve.evaluate_point(k, parameter).map_err(failure)?);
        }
        if all_on {
            found.push(id);
        }
    }
    exactly(found, count, what)
}

/// Every face whose surface point at the middle of its parameter box satisfies `lies_on`;
/// exactly `count` of them.
pub fn faces(
    k: &Kernel,
    body: &Brep,
    count: usize,
    what: &str,
    lies_on: impl Fn(Point3) -> bool,
) -> Built<Vec<FaceId>> {
    let mut found = Vec::new();
    for &id in body.face_list() {
        let face = body.face(id).map_err(failure)?;
        let Some(surface) = face.surface.as_ref() else {
            continue;
        };
        if lies_on(surface.evaluate_point(k, face.uv_domain.mid()).map_err(failure)?) {
            found.push(id);
        }
    }
    exactly(found, count, what)
}

fn exactly<T>(found: Vec<T>, count: usize, what: &str) -> Built<Vec<T>> {
    if found.len() == count {
        Ok(found)
    } else {
        Err(Failure::Error(format!("selección de {what}: se esperaban {count}, hay {}", found.len())))
    }
}

/// True when `value` is within `ON_TOLERANCE` of `target`.
pub fn near(value: f64, target: f64) -> bool {
    (value - target).abs() < ON_TOLERANCE
}

/// Distance of `p` from the axis through `center` (x, y) parallel to z.
pub fn radial(p: Point3, center: [f64; 2]) -> f64 {
    (p.x - center[0]).hypot(p.y - center[1])
}
