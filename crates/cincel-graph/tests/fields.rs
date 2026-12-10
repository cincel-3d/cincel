//! Field nodes meshed through the graph: closed, accurate to the resolution, cached, and refused
//! by the exact path with a reason.

use cincel_field::Field;
use cincel_graph::{Evaluator, Graph, Node, Number};
use cincel_kernel::Resolution;

fn sphere_node(graph: &mut Graph, radius: f64) -> cincel_graph::NodeId {
    let field: Field = serde_json::from_str(&format!(r#"{{"kind":"sphere","radius":{radius}}}"#)).unwrap();
    graph.add(Node::Field { field, name: "ball".into(), cell: None })
}

#[test]
fn a_sphere_field_meshes_to_the_sphere_volume() {
    let mut graph = Graph::default();
    let node = sphere_node(&mut graph, 10.0);
    let mut evaluator = Evaluator::new(Resolution::default());
    let solid = evaluator.evaluate(&graph, node).unwrap();
    let exact = 4.0 / 3.0 * std::f64::consts::PI * 1000.0;
    assert!((solid.volume() - exact).abs() < exact * 0.005, "{} vs {exact}", solid.volume());
    let part = solid.to_part("ball", Default::default());
    assert_eq!(part.faces.len(), 1);
    assert_eq!(part.faces[0].label, "ball.surface");
}

#[test]
fn fields_have_no_exact_form() {
    let mut graph = Graph::default();
    let node = sphere_node(&mut graph, 4.0);
    let error = Evaluator::new(Resolution::default()).exact(&graph, node).unwrap_err();
    assert!(error.error.to_string().contains("no exact (B-rep) form"), "{}", error.error);
}

#[test]
fn a_too_fine_cell_names_the_finest_allowed() {
    let mut graph = Graph::default();
    let field: Field = serde_json::from_str(r#"{"kind":"sphere","radius":10}"#).unwrap();
    let node = graph.add(Node::Field { field, name: "ball".into(), cell: Some(Number(0.001)) });
    let error = Evaluator::new(Resolution::default()).evaluate(&graph, node).unwrap_err();
    assert!(error.error.to_string().contains("use cell >="), "{}", error.error);
}
