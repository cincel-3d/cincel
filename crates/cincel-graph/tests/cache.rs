//! Re-running a changed script rebuilds only the nodes that changed.

use cincel_graph::{AxisKey, Evaluator, Graph, Node, NodeId, Primitive, numbers};
use cincel_kernel::Resolution;

fn plate_with_hole(graph: &mut Graph, hole_x: f64) -> NodeId {
    let plate =
        graph.add(Node::Primitive { shape: Primitive::Box { size: numbers([20.0, 20.0, 2.0]) }, name: "plate".into() });
    let hole = graph.add(Node::Primitive {
        shape: Primitive::Cylinder {
            radius_bottom: cincel_graph::Number(1.0),
            radius_top: cincel_graph::Number(1.0),
            height: cincel_graph::Number(4.0),
            axis: AxisKey::Z,
        },
        name: "hole".into(),
    });
    let placed = graph.add(Node::Translate { input: hole, offset: numbers([hole_x, 0.0, 0.0]) });
    graph.add(Node::Cut { target: plate, tools: vec![placed] })
}

#[test]
fn unchanged_nodes_come_from_the_cache() {
    let mut graph = Graph::default();
    let mut evaluator = Evaluator::new(Resolution::default());
    let first = plate_with_hole(&mut graph, 0.0);
    evaluator.evaluate(&graph, first).unwrap();
    assert_eq!(evaluator.stats().builds, 4);

    let moved = plate_with_hole(&mut graph, 5.0);
    let solid = evaluator.evaluate(&graph, moved).unwrap();
    // Plate and cylinder are reused; only the new translate and the new cut are built.
    assert_eq!(evaluator.stats().builds, 6);
    assert_eq!(solid.facts().genus, 1);
}
