//! A graph of boxes (a hollowed frame, a turned flag, a cylinder) read as a Minecraft model and
//! written as Java, Bedrock and Blockbench files.

use cincel_graph::{AxisKey, Graph, Node, NodeId, Primitive, numbers};
use cincel_minecraft::{
    Misfit, PartElements, TurnSupport, bedrock_geometry, blockbench_project, build, element, extract, java_model,
    texture_png,
};

fn add_box(graph: &mut Graph, size: [f64; 3]) -> NodeId {
    graph.add(Node::Primitive { shape: Primitive::Box { size: numbers(size) }, name: "box".into() })
}

fn moved(graph: &mut Graph, input: NodeId, offset: [f64; 3]) -> NodeId {
    graph.add(Node::Translate { input, offset: numbers(offset) })
}

fn elements_of(graph: &Graph, node: NodeId, support: TurnSupport) -> PartElements {
    let extraction = extract(graph, node);
    assert!(extraction.misfits.is_empty(), "{:?}", extraction.misfits);
    let elements = extraction.boxes.iter().map(|placed| element(placed, support).unwrap()).collect();
    PartElements { name: "part".into(), color: [200, 100, 50], elements }
}

#[test]
fn a_hollow_frame_becomes_four_walls_and_writes_three_formats() {
    let mut graph = Graph::default();
    let outer = add_box(&mut graph, [12.0, 12.0, 4.0]);
    let inner = add_box(&mut graph, [8.0, 8.0, 6.0]);
    let frame = graph.add(Node::Cut { target: outer, tools: vec![inner] });
    let frame = moved(&mut graph, frame, [0.0, 0.0, 2.0]);
    let part = elements_of(&graph, frame, TurnSupport::SingleAxisSteps);
    assert_eq!(part.elements.len(), 4);
    let model = build(&[part], None).unwrap();
    // Inner faces of the walls show; faces where two walls meet are buried and dropped.
    let faces: usize = model.elements.iter().map(|element| element.faces.len()).sum();
    assert!(faces < 24, "{faces}");
    let names = vec!["frame".to_owned()];
    let java = java_model(&model, &names, "demo:block/frame", true);
    let first = &java["elements"][0];
    assert!(first["from"][1] == 0 && first["to"][1] == 4, "{first}");
    assert_eq!(first["faces"]["down"]["cullface"], "down");
    let bedrock = bedrock_geometry(&model, &names, "frame");
    assert_eq!(bedrock["minecraft:geometry"][0]["bones"][0]["cubes"].as_array().unwrap().len(), 4);
    let png = texture_png(&model).unwrap();
    let project = blockbench_project(&model, &names, "frame", &png);
    assert!(project["textures"][0]["source"].as_str().unwrap().starts_with("data:image/png;base64,"));
}

#[test]
fn turns_follow_the_version_and_round_shapes_are_misfits() {
    let mut graph = Graph::default();
    let flag = add_box(&mut graph, [1.0, 4.0, 3.0]);
    let turned = graph.add(Node::Rotate { input: flag, degrees: numbers([0.0, 0.0, 30.0]), pivot: numbers([0.0; 3]) });
    let extraction = extract(&graph, turned);
    assert!(element(&extraction.boxes[0], TurnSupport::SingleAxisSteps).is_err());
    let free = element(&extraction.boxes[0], TurnSupport::SingleAxis).unwrap();
    assert_eq!(
        free.rotation.unwrap().single_axis().map(|(axis, angle)| (axis.name(), angle.round())),
        Some(("y", 30.0))
    );
    let pole = graph.add(Node::Primitive {
        shape: Primitive::Cylinder {
            radius_bottom: numbers([1.0])[0],
            radius_top: numbers([1.0])[0],
            height: numbers([3.0])[0],
            axis: AxisKey::Z,
        },
        name: "pole".into(),
    });
    let both = graph.add(Node::Fuse { inputs: vec![turned, pole] });
    assert_eq!(extract(&graph, both).misfits, vec![(pole, Misfit::Cylinder)]);
}
