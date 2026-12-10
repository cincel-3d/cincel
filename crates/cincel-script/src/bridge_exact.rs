//! The script calls that build shapes the mesh primitives cannot: exact-only ones (sweeps, lofts,
//! fillet, chamfer, shell) and implicit fields, validated into graph keys at the boundary.

use cincel_graph::{Node, NodeId, Number, OutlineKey, PathKey, Primitive, SectionKey, numbers};
use serde::Deserialize;

/// A closed 2D outline as the prelude sends it: `{ polygon }` or `{ radius, center }`.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct OutlineCall {
    polygon: Option<Vec<[f64; 2]>>,
    radius: Option<f64>,
    center: Option<[f64; 2]>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct HelixCall {
    radius: f64,
    pitch: f64,
    turns: f64,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct PathCall {
    points: Option<Vec<[f64; 3]>>,
    bend: Option<f64>,
    smooth: Option<bool>,
    helix: Option<HelixCall>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct SectionCall {
    z: f64,
    polygon: Option<Vec<[f64; 2]>>,
    radius: Option<f64>,
    center: Option<[f64; 2]>,
}

impl OutlineCall {
    fn key(self, what: &str) -> Result<OutlineKey, String> {
        match (self.polygon, self.radius) {
            (Some(points), None) => Ok(OutlineKey::Polygon(points.into_iter().map(numbers).collect())),
            (None, Some(radius)) => {
                Ok(OutlineKey::Circle { center: numbers(self.center.unwrap_or([0.0, 0.0])), radius: Number(radius) })
            }
            _ => Err(format!("{what}: give either a list of [x, y] points or {{ radius }} for a circle")),
        }
    }
}

impl PathCall {
    fn key(self) -> Result<PathKey, String> {
        match (self.points, self.helix) {
            (Some(_), Some(_)) => Err("sweep path: give either points or a helix, not both".into()),
            (None, Some(HelixCall { radius, pitch, turns })) => {
                Ok(PathKey::Helix { radius: Number(radius), pitch: Number(pitch), turns: Number(turns) })
            }
            (Some(points), None) => {
                let points: Vec<_> = points.into_iter().map(numbers).collect();
                if self.smooth.unwrap_or(false) {
                    Ok(PathKey::Smooth { points })
                } else {
                    Ok(PathKey::Points { points, bend: Number(self.bend.unwrap_or(0.0)) })
                }
            }
            (None, None) => {
                Err("sweep path: give { points: [[x, y, z], ...] } or { helix: { radius, pitch, turns } }".into())
            }
        }
    }
}

pub(crate) fn sweep(outline: OutlineCall, path: PathCall, name: String) -> Result<Node, String> {
    let shape = Primitive::Sweep { outline: outline.key("sweep profile")?, path: path.key()? };
    Ok(Node::Primitive { shape, name })
}

pub(crate) fn loft(sections: Vec<SectionCall>, smooth: bool, name: String) -> Result<Node, String> {
    let sections = sections
        .into_iter()
        .enumerate()
        .map(|(index, section)| {
            let outline = OutlineCall { polygon: section.polygon, radius: section.radius, center: section.center };
            Ok(SectionKey { z: Number(section.z), outline: outline.key(&format!("loft section {index}"))? })
        })
        .collect::<Result<Vec<_>, String>>()?;
    Ok(Node::Primitive { shape: Primitive::Loft { sections, smooth }, name })
}

pub(crate) fn field(field: cincel_field::Field, name: String, cell: Option<f64>) -> Result<Node, String> {
    field.validate()?;
    if let Some(cell) = cell.filter(|cell| !(*cell > 0.0 && cell.is_finite())) {
        return Err(format!("field cell is {cell}; expected a positive size"));
    }
    Ok(Node::Field { field, name, cell: cell.map(Number) })
}

pub(crate) fn smooth(input: NodeId, sharp: Option<String>, angle: Option<f64>) -> Result<Node, String> {
    if let Some(angle) = angle.filter(|angle| !(*angle > 0.0 && *angle < 180.0)) {
        return Err(format!("smooth angle is {angle}; expected degrees between 0 and 180"));
    }
    Ok(Node::Smooth { input, sharp, angle: angle.map(Number) })
}

pub(crate) fn fillet(input: NodeId, edges: String, radius: f64) -> Node {
    Node::Fillet { input, edges, radius: Number(radius) }
}

pub(crate) fn chamfer(input: NodeId, edges: String, distance: f64) -> Node {
    Node::Chamfer { input, edges, distance: Number(distance) }
}

pub(crate) fn shell(input: NodeId, openings: Option<String>, thickness: f64, outward: bool) -> Node {
    Node::Shell { input, openings, thickness: Number(thickness), outward }
}
