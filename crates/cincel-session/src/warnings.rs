//! Silent mistakes made loud: cuts that hit nothing, fuses of parts that never touch, cuts that split
//! a part in two. A script can run without errors and still be wrong in exactly these ways.

use cincel_graph::{EvaluationError, Evaluator, Graph, Node, NodeId};
use std::collections::{HashMap, HashSet};

/// A cut changing volume by less than this fraction of the target removed nothing on purpose.
const NO_OP_RELATIVE_VOLUME: f64 = 1e-9;

#[derive(Debug, Clone, PartialEq)]
pub struct Warning {
    /// The node to blame; the session maps it back to a script line.
    pub node: NodeId,
    pub message: String,
}

/// Checks every node reachable from `roots`, reusing results for nodes checked in earlier runs.
pub(crate) fn collect(
    graph: &Graph,
    evaluator: &mut Evaluator,
    roots: &[NodeId],
    checked: &mut HashMap<NodeId, Vec<Warning>>,
) -> Result<Vec<Warning>, EvaluationError> {
    let mut visited = HashSet::new();
    let mut pending: Vec<NodeId> = roots.to_vec();
    let mut warnings = Vec::new();
    while let Some(id) = pending.pop() {
        if !visited.insert(id) {
            continue;
        }
        let node = graph.node(id);
        pending.extend(node.inputs());
        if let std::collections::hash_map::Entry::Vacant(entry) = checked.entry(id) {
            entry.insert(check(graph, evaluator, id, node)?);
        }
        warnings.extend(checked[&id].iter().cloned());
    }
    warnings.sort_by_key(|warning| warning.node);
    Ok(warnings)
}

fn check(graph: &Graph, evaluator: &mut Evaluator, id: NodeId, node: &Node) -> Result<Vec<Warning>, EvaluationError> {
    let warn = |node: NodeId, message: String| Warning { node, message };
    let mut found = Vec::new();
    match node {
        Node::Cut { target, tools } => {
            let target_solid = evaluator.evaluate(graph, *target)?;
            let target_bounds = target_solid.bounds();
            for tool in tools {
                if !boxes_overlap(target_bounds, evaluator.evaluate(graph, *tool)?.bounds()) {
                    found.push(warn(*tool, "cut tool misses its target entirely".into()));
                }
            }
            let result = evaluator.evaluate(graph, id)?;
            let removed = target_solid.volume() - result.volume();
            if found.is_empty() && removed.abs() <= NO_OP_RELATIVE_VOLUME * target_solid.volume().abs() {
                found.push(warn(id, "cut removed nothing".into()));
            }
            let (before, after) = (target_solid.facts().bodies, result.facts().bodies);
            if after > before {
                found.push(warn(id, format!("cut split the part into {after} pieces")));
            }
        }
        Node::Fuse { .. } => {
            let bodies = evaluator.evaluate(graph, id)?.facts().bodies;
            if bodies > 1 {
                found.push(warn(id, format!("fused solids do not touch: {bodies} separate bodies")));
            }
        }
        Node::Intersect { .. } if evaluator.evaluate(graph, id)?.is_empty() => {
            found.push(warn(id, "intersection is empty".into()));
        }
        _ => {}
    }
    Ok(found)
}

pub(crate) fn boxes_overlap(first: Option<([f64; 3], [f64; 3])>, second: Option<([f64; 3], [f64; 3])>) -> bool {
    let (Some(first), Some(second)) = (first, second) else {
        return false;
    };
    (0..3).all(|axis| first.0[axis] < second.1[axis] && second.0[axis] < first.1[axis])
}
