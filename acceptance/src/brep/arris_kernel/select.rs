//! Picks edges and faces of an arris body by where they are, so every case names the same
//! geometric entity no matter how the kernel numbered it.

use super::convert::point;
use crate::brep::kernel::Failure;
use arris::check::classify::{Classification, classify_point};
use arris::math::Point3;
use arris::topo::{Body, Edge, Face, Model};

/// How far (mm) a probe may be from the geometry it names.
const PROBE_TOLERANCE: f64 = 1e-6;

/// Where a wanted edge lies, judged at the middle of its parameter range.
#[derive(Debug, Clone, Copy)]
pub enum EdgeAt {
    /// An edge whose midpoint is this point.
    Midpoint([f64; 3]),
    /// Every edge whose midpoint has this z (a top or bottom rim).
    Height(f64),
    /// A circle of `radius` about the z line through `center`, at height `z`.
    ZCircle { center: [f64; 2], radius: f64, z: f64 },
    /// A circle of `radius` about the x line through (y, z) = `center`, at abscissa `x`.
    XCircle { center: [f64; 2], radius: f64, x: f64 },
}

impl EdgeAt {
    fn holds(self, mid: Point3) -> bool {
        let near = |a: f64, b: f64| (a - b).abs() < PROBE_TOLERANCE;
        match self {
            EdgeAt::Midpoint(at) => (mid - point(at)).norm() < PROBE_TOLERANCE,
            EdgeAt::Height(z) => near(mid.z, z),
            EdgeAt::ZCircle { center, radius, z } => {
                near(mid.z, z) && near((mid.x - center[0]).hypot(mid.y - center[1]), radius)
            }
            EdgeAt::XCircle { center, radius, x } => {
                near(mid.x, x) && near((mid.y - center[0]).hypot(mid.z - center[1]), radius)
            }
        }
    }
}

fn midpoint(model: &Model, edge: Edge) -> Result<Option<Point3>, Failure> {
    let entity = model.edge(edge.id).map_err(|error| Failure::Error(error.to_string()))?;
    let Some((curve, range)) = entity.curve() else {
        return Ok(None);
    };
    let curve = model.curve(curve).map_err(|error| Failure::Error(error.to_string()))?;
    Ok(Some(curve.point(range.midpoint())))
}

/// Every edge matching any of `wanted`; fails naming the probe that matched nothing.
pub fn edges(model: &Model, body: Body, wanted: &[EdgeAt]) -> Result<Vec<Edge>, Failure> {
    let all = model.edges(body).map_err(|error| Failure::Error(error.to_string()))?;
    let mut located = Vec::with_capacity(all.len());
    for edge in all {
        if let Some(mid) = midpoint(model, edge)? {
            located.push((edge, mid));
        }
    }
    let mut chosen = Vec::new();
    for probe in wanted {
        let matches: Vec<Edge> = located.iter().filter(|(_, mid)| probe.holds(*mid)).map(|(edge, _)| *edge).collect();
        if matches.is_empty() {
            return Err(Failure::Error(format!("ninguna arista en {probe:?}")));
        }
        for edge in matches {
            if !chosen.contains(&edge) {
                chosen.push(edge);
            }
        }
    }
    Ok(chosen)
}

/// The face the point `on` lies on.
pub fn face_at(model: &Model, body: Body, on: [f64; 3]) -> Result<Face, Failure> {
    let place = classify_point(model, body, point(on)).map_err(|error| Failure::Error(error.to_string()))?;
    let faces = model.faces(body).map_err(|error| Failure::Error(error.to_string()))?;
    // The face may be used reversed in this body (a hole wall), so match by id alone.
    let on_face = |face: &Face| matches!(place, Classification::On(shape) if shape.id == face.shape().id);
    faces
        .into_iter()
        .find(on_face)
        .ok_or_else(|| Failure::Error(format!("el punto {on:?} no está en una cara sino {place:?}")))
}
