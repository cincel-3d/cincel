//! The operations a graph can hold. Parameters are stored as `Number`s so nodes are hashable.

use crate::graph::NodeId;
use crate::number::Number;
use crate::sketch_key::{OutlineKey, PathKey, SectionKey};
use cincel_field::Field;
use cincel_kernel::Axis;

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum Primitive {
    Box {
        size: [Number; 3],
    },
    Cylinder {
        radius_bottom: Number,
        radius_top: Number,
        height: Number,
        axis: AxisKey,
    },
    Sphere {
        radius: Number,
    },
    Extrude {
        outline: Vec<[Number; 2]>,
        holes: Vec<Vec<[Number; 2]>>,
        height: Number,
    },
    Revolve {
        profile: Vec<[Number; 2]>,
        degrees: Number,
    },
    /// Exact only: a profile carried along a path.
    Sweep {
        outline: OutlineKey,
        path: PathKey,
    },
    /// Exact only: a solid through stacked sections, ruled or smooth.
    Loft {
        sections: Vec<SectionKey>,
        smooth: bool,
    },
}

impl Primitive {
    /// Shapes the mesh kernel cannot build: they are made exactly, then tessellated.
    pub fn is_exact_only(&self) -> bool {
        matches!(self, Primitive::Sweep { .. } | Primitive::Loft { .. })
    }
}

/// `Axis` mirrored here because the kernel type does not implement `Hash`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum AxisKey {
    X,
    Y,
    Z,
}

impl From<Axis> for AxisKey {
    fn from(axis: Axis) -> Self {
        match axis {
            Axis::X => AxisKey::X,
            Axis::Y => AxisKey::Y,
            Axis::Z => AxisKey::Z,
        }
    }
}

impl From<AxisKey> for Axis {
    fn from(axis: AxisKey) -> Self {
        match axis {
            AxisKey::X => Axis::X,
            AxisKey::Y => Axis::Y,
            AxisKey::Z => Axis::Z,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum Node {
    /// `name` labels the primitive's faces (`name.top`…), so it is part of its identity.
    Primitive {
        shape: Primitive,
        name: String,
    },
    Translate {
        input: NodeId,
        offset: [Number; 3],
    },
    Rotate {
        input: NodeId,
        degrees: [Number; 3],
        pivot: [Number; 3],
    },
    Scale {
        input: NodeId,
        factors: [Number; 3],
    },
    Mirror {
        input: NodeId,
        normal: [Number; 3],
    },
    /// `tools` are removed from `target` in one batched kernel call.
    Cut {
        target: NodeId,
        tools: Vec<NodeId>,
    },
    Fuse {
        inputs: Vec<NodeId>,
    },
    /// A union of bodies meant to stay apart (a bearing's balls, a barrel's hoops): built like a
    /// fuse, but separate bodies are expected, not warned about.
    Group {
        inputs: Vec<NodeId>,
    },
    Intersect {
        first: NodeId,
        second: NodeId,
    },
    /// Rounds the edges `edges` names (see the exact kernel's selectors) with `radius`.
    Fillet {
        input: NodeId,
        edges: String,
        radius: Number,
    },
    Chamfer {
        input: NodeId,
        edges: String,
        distance: Number,
    },
    /// An implicit (signed-distance) solid, meshed on a grid of `cell` spacing; mesh only.
    Field {
        field: Field,
        name: String,
        cell: Option<Number>,
    },
    /// Turns the mesh into the smooth surface through its vertices (subdivision); edges `sharp`
    /// names or folded more than `angle` degrees stay creased. Mesh only.
    Smooth {
        input: NodeId,
        sharp: Option<String>,
        angle: Option<Number>,
    },
    /// Hollows to walls of `thickness`, opening the faces `openings` names.
    Shell {
        input: NodeId,
        openings: Option<String>,
        thickness: Number,
        outward: bool,
    },
}

impl Node {
    /// Operations only the exact kernel can do; their inputs are evaluated exactly too.
    pub fn is_exact_only(&self) -> bool {
        match self {
            Node::Primitive { shape, .. } => shape.is_exact_only(),
            Node::Fillet { .. } | Node::Chamfer { .. } | Node::Shell { .. } => true,
            _ => false,
        }
    }

    /// Nodes this one reads from, in evaluation order.
    pub fn inputs(&self) -> Vec<NodeId> {
        match self {
            Node::Primitive { .. } | Node::Field { .. } => Vec::new(),
            Node::Translate { input, .. }
            | Node::Rotate { input, .. }
            | Node::Scale { input, .. }
            | Node::Mirror { input, .. }
            | Node::Fillet { input, .. }
            | Node::Chamfer { input, .. }
            | Node::Shell { input, .. }
            | Node::Smooth { input, .. } => {
                vec![*input]
            }
            Node::Cut { target, tools } => std::iter::once(*target).chain(tools.iter().copied()).collect(),
            Node::Fuse { inputs } | Node::Group { inputs } => inputs.clone(),
            Node::Intersect { first, second } => vec![*first, *second],
        }
    }
}
