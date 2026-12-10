//! Turns each JSON call from the prelude into a graph node, validating values at the boundary so a
//! NaN or a wrong type fails on the line that made it.

use crate::bridge_exact::{self, OutlineCall, PathCall, SectionCall};
use crate::material::parse_material;
use cincel_graph::{AxisKey, Graph, Node, NodeId, Number, Primitive, numbers};
use cincel_session::{Check, CheckKind, PartDeclaration, SourceLines};
use serde::Deserialize;

#[derive(Deserialize)]
#[serde(tag = "op", rename_all = "camelCase", rename_all_fields = "camelCase", deny_unknown_fields)]
enum Call {
    Box { size: [f64; 3], name: String },
    Cylinder { radius_bottom: f64, radius_top: f64, height: f64, axis: String, name: String },
    Sphere { radius: f64, name: String },
    Extrude { outline: Vec<[f64; 2]>, holes: Vec<Vec<[f64; 2]>>, height: f64, name: String },
    Revolve { profile: Vec<[f64; 2]>, degrees: f64, name: String },
    Move { input: u32, offset: [f64; 3] },
    Rotate { input: u32, degrees: [f64; 3], pivot: [f64; 3] },
    Scale { input: u32, factors: [f64; 3] },
    Mirror { input: u32, normal: [f64; 3] },
    Cut { target: u32, tools: Vec<u32> },
    Fuse { inputs: Vec<u32> },
    Group { inputs: Vec<u32> },
    Intersect { first: u32, second: u32 },
    Sweep { outline: OutlineCall, path: PathCall, name: String },
    Loft { sections: Vec<SectionCall>, smooth: bool, name: String },
    Field { field: cincel_field::Field, name: String, cell: Option<f64> },
    Smooth { input: u32, sharp: Option<String>, angle: Option<f64> },
    Fillet { input: u32, edges: String, radius: f64 },
    Chamfer { input: u32, edges: String, distance: f64 },
    Shell { input: u32, openings: Option<String>, thickness: f64, outward: bool },
    Part { name: String, shape: u32, color: Option<String>, metallic: Option<f64>, roughness: Option<f64> },
    Check { part: String, kind: String, values: Vec<f64>, other: Option<String>, tolerance: f64 },
}

/// Graph plus everything a script run produced. Handles given to JS index `nodes`.
#[derive(Default)]
pub(crate) struct Recorder {
    pub graph: Graph,
    pub nodes: Vec<NodeId>,
    pub lines: SourceLines,
    pub parts: Vec<PartDeclaration>,
    pub printed: Vec<String>,
    pub checks: Vec<Check>,
}

/// JSON turns NaN and Infinity into null, which serde then reports as a type mismatch.
const NON_FINITE_HINT: &str =
    "a number is NaN or Infinity (check divisions, undefined variables and spec axes no view shows)";

impl Recorder {
    /// Records one call; returns the handle of the new node (parts return their shape's handle).
    pub fn record(&mut self, json: &str, line: Option<u32>) -> Result<u32, String> {
        let call: Call = serde_json::from_str(json).map_err(|error| {
            let text = error.to_string();
            if text.contains("null") { NON_FINITE_HINT.to_string() } else { text }
        })?;
        let node = match call {
            Call::Part { name, shape, color, metallic, roughness } => {
                let material = parse_material(color.as_deref(), metallic, roughness)?;
                let node = self.node(shape)?;
                self.parts.push(PartDeclaration { name, node, material });
                return Ok(shape);
            }
            Call::Check { part, kind, values, other, tolerance } => {
                let kind = check_kind(&kind, &values, other)?;
                self.checks.push(Check { part, kind, tolerance, line });
                return Ok(0);
            }
            other => self.to_node(other)?,
        };
        let id = self.graph.add(node);
        if let Some(line) = line {
            self.lines.entry(id).or_insert(line);
        }
        self.nodes.push(id);
        Ok((self.nodes.len() - 1) as u32)
    }

    fn node(&self, handle: u32) -> Result<NodeId, String> {
        self.nodes.get(handle as usize).copied().ok_or_else(|| format!("unknown shape handle {handle}"))
    }

    fn nodes_of(&self, handles: &[u32]) -> Result<Vec<NodeId>, String> {
        handles.iter().map(|handle| self.node(*handle)).collect()
    }

    fn to_node(&self, call: Call) -> Result<Node, String> {
        let points = |list: Vec<[f64; 2]>| list.into_iter().map(numbers).collect::<Vec<_>>();
        Ok(match call {
            Call::Box { size, name } => primitive(Primitive::Box { size: numbers(size) }, name),
            Call::Cylinder { radius_bottom, radius_top, height, axis, name } => primitive(
                Primitive::Cylinder {
                    radius_bottom: Number(radius_bottom),
                    radius_top: Number(radius_top),
                    height: Number(height),
                    axis: parse_axis(&axis)?,
                },
                name,
            ),
            Call::Sphere { radius, name } => primitive(Primitive::Sphere { radius: Number(radius) }, name),
            Call::Extrude { outline, holes, height, name } => primitive(
                Primitive::Extrude {
                    outline: points(outline),
                    holes: holes.into_iter().map(points).collect(),
                    height: Number(height),
                },
                name,
            ),
            Call::Revolve { profile, degrees, name } => {
                primitive(Primitive::Revolve { profile: points(profile), degrees: Number(degrees) }, name)
            }
            Call::Move { input, offset } => Node::Translate { input: self.node(input)?, offset: numbers(offset) },
            Call::Rotate { input, degrees, pivot } => {
                Node::Rotate { input: self.node(input)?, degrees: numbers(degrees), pivot: numbers(pivot) }
            }
            Call::Scale { input, factors } => Node::Scale { input: self.node(input)?, factors: numbers(factors) },
            Call::Mirror { input, normal } => Node::Mirror { input: self.node(input)?, normal: numbers(normal) },
            Call::Cut { target, tools } => Node::Cut { target: self.node(target)?, tools: self.nodes_of(&tools)? },
            Call::Fuse { inputs } => Node::Fuse { inputs: self.nodes_of(&inputs)? },
            Call::Group { inputs } => Node::Group { inputs: self.nodes_of(&inputs)? },
            Call::Intersect { first, second } => {
                Node::Intersect { first: self.node(first)?, second: self.node(second)? }
            }
            Call::Sweep { outline, path, name } => bridge_exact::sweep(outline, path, name)?,
            Call::Loft { sections, smooth, name } => bridge_exact::loft(sections, smooth, name)?,
            Call::Field { field, name, cell } => bridge_exact::field(field, name, cell)?,
            Call::Smooth { input, sharp, angle } => bridge_exact::smooth(self.node(input)?, sharp, angle)?,
            Call::Fillet { input, edges, radius } => bridge_exact::fillet(self.node(input)?, edges, radius),
            Call::Chamfer { input, edges, distance } => bridge_exact::chamfer(self.node(input)?, edges, distance),
            Call::Shell { input, openings, thickness, outward } => {
                bridge_exact::shell(self.node(input)?, openings, thickness, outward)
            }
            Call::Part { .. } | Call::Check { .. } => unreachable!("handled by `record`"),
        })
    }
}

fn check_kind(kind: &str, values: &[f64], other: Option<String>) -> Result<CheckKind, String> {
    let other_part = || other.clone().ok_or_else(|| format!("expect().{kind} needs another part name"));
    let triple = || <[f64; 3]>::try_from(values).map_err(|_| format!("expect().{kind} needs x, y, z"));
    let single = || values.first().copied().ok_or_else(|| format!("expect().{kind} needs a value"));
    Ok(match kind {
        "size" => CheckKind::Size(triple()?),
        "center" => CheckKind::Center(triple()?),
        "volume" => CheckKind::Volume(single()?),
        "holes" => CheckKind::Holes(single()? as i32),
        "bodies" => CheckKind::Bodies(single()? as usize),
        "touches" => CheckKind::Touches(other_part()?),
        "apart" => CheckKind::Apart(other_part()?),
        unknown => return Err(format!("unknown check `{unknown}`")),
    })
}

fn primitive(shape: Primitive, name: String) -> Node {
    Node::Primitive { shape, name }
}

fn parse_axis(axis: &str) -> Result<AxisKey, String> {
    match axis {
        "x" | "X" => Ok(AxisKey::X),
        "y" | "Y" => Ok(AxisKey::Y),
        "z" | "Z" => Ok(AxisKey::Z),
        other => Err(format!("axis \"{other}\" is not valid; use \"x\", \"y\" or \"z\"")),
    }
}
