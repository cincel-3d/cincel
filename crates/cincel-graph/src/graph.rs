//! Append-only arena of hash-consed nodes. Adding an expression that already exists returns the old
//! id, which is what makes the evaluation cache hit across runs. Cut-of-cut and fuse-of-fuse chains
//! are flattened on insertion so the kernel always sees one batch.

use crate::node::Node;
use std::collections::HashMap;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct NodeId(u32);

impl NodeId {
    pub fn index(self) -> usize {
        self.0 as usize
    }
}

#[derive(Debug, Default)]
pub struct Graph {
    nodes: Vec<Node>,
    id_of: HashMap<Node, NodeId>,
}

impl Graph {
    pub fn node(&self, id: NodeId) -> &Node {
        &self.nodes[id.index()]
    }

    pub fn len(&self) -> usize {
        self.nodes.len()
    }

    pub fn is_empty(&self) -> bool {
        self.nodes.is_empty()
    }

    pub fn add(&mut self, node: Node) -> NodeId {
        let node = self.flattened(node);
        if let Some(&existing) = self.id_of.get(&node) {
            return existing;
        }
        let id = NodeId(u32::try_from(self.nodes.len()).expect("graph exceeds u32::MAX nodes"));
        self.nodes.push(node.clone());
        self.id_of.insert(node, id);
        id
    }

    fn flattened(&self, node: Node) -> Node {
        match node {
            Node::Cut { target, mut tools } => match self.node(target) {
                // (a - b) - c  ==  a - (b ∪ c): one subtraction instead of two.
                Node::Cut { target: inner_target, tools: inner_tools } => {
                    let mut all_tools = inner_tools.clone();
                    all_tools.append(&mut tools);
                    Node::Cut { target: *inner_target, tools: all_tools }
                }
                _ => Node::Cut { target, tools },
            },
            Node::Fuse { inputs } => Node::Fuse {
                inputs: inputs
                    .into_iter()
                    .flat_map(|input| match self.node(input) {
                        Node::Fuse { inputs: inner } => inner.clone(),
                        _ => vec![input],
                    })
                    .collect(),
            },
            other => other,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::node::Primitive;
    use crate::number::numbers;

    fn cube(graph: &mut Graph, name: &str) -> NodeId {
        graph.add(Node::Primitive { shape: Primitive::Box { size: numbers([1.0, 1.0, 1.0]) }, name: name.into() })
    }

    #[test]
    fn identical_expressions_share_a_node() {
        let mut graph = Graph::default();
        assert_eq!(cube(&mut graph, "a"), cube(&mut graph, "a"));
        assert_ne!(cube(&mut graph, "a"), cube(&mut graph, "b"));
    }

    #[test]
    fn chained_cuts_flatten_into_one_batch() {
        let mut graph = Graph::default();
        let (base, first, second) = (cube(&mut graph, "base"), cube(&mut graph, "one"), cube(&mut graph, "two"));
        let once = graph.add(Node::Cut { target: base, tools: vec![first] });
        let twice = graph.add(Node::Cut { target: once, tools: vec![second] });
        assert_eq!(graph.node(twice), &Node::Cut { target: base, tools: vec![first, second] });
    }
}
