//! Colliders from modeling graphs: fused primitives stay exact, transforms move their frames,
//! convex leftovers become one hull, and a drilled block is decomposed around its hole.

use cincel_collision::{ColliderKind, part_collider};
use cincel_graph::{AxisKey, Evaluator, Graph, Node, NodeId, Primitive, numbers};
use cincel_kernel::Resolution;
use cincel_scene::CollisionShape;

fn primitive(graph: &mut Graph, shape: Primitive) -> NodeId {
    graph.add(Node::Primitive { shape, name: "piece".into() })
}

fn cuboid(graph: &mut Graph, size: [f64; 3]) -> NodeId {
    primitive(graph, Primitive::Box { size: numbers(size) })
}

fn cylinder(graph: &mut Graph, radius_bottom: f64, radius_top: f64, height: f64, axis: AxisKey) -> NodeId {
    let [radius_bottom, radius_top, height] = numbers([radius_bottom, radius_top, height]);
    primitive(graph, Primitive::Cylinder { radius_bottom, radius_top, height, axis })
}

fn moved(graph: &mut Graph, input: NodeId, offset: [f64; 3]) -> NodeId {
    graph.add(Node::Translate { input, offset: numbers(offset) })
}

fn shapes_of(graph: &Graph, node: NodeId, kind: ColliderKind) -> Vec<CollisionShape> {
    part_collider(graph, &mut Evaluator::new(Resolution::default()), node, kind).unwrap().shapes
}

fn assert_near(actual: [f64; 3], expected: [f64; 3]) {
    assert!((0..3).all(|axis| (actual[axis] - expected[axis]).abs() < 1e-9), "{actual:?} != {expected:?}");
}

#[test]
fn a_fuse_of_a_moved_box_and_a_turned_cylinder_stays_exact() {
    let mut graph = Graph::default();
    let slab = cuboid(&mut graph, [80.0, 60.0, 10.0]);
    let slab = moved(&mut graph, slab, [0.0, 0.0, 5.0]);
    let post = cylinder(&mut graph, 4.0, 4.0, 50.0, AxisKey::Z);
    let post = graph.add(Node::Rotate { input: post, degrees: numbers([90.0, 0.0, 0.0]), pivot: numbers([0.0; 3]) });
    let post = moved(&mut graph, post, [0.0, 0.0, 30.0]);
    let part = graph.add(Node::Fuse { inputs: vec![slab, post] });
    let shapes = shapes_of(&graph, part, ColliderKind::Pieces);
    let [CollisionShape::Box { center, size, .. }, CollisionShape::Cylinder { center: post_center, axes, height, .. }] =
        shapes.as_slice()
    else {
        panic!("expected a box and a cylinder, got {shapes:?}")
    };
    assert_near(*center, [0.0, 0.0, 5.0]);
    assert_near(*size, [80.0, 60.0, 10.0]);
    assert_near(*post_center, [0.0, 0.0, 30.0]);
    // Turned 90° about X, the post's axis now runs along -Y.
    assert_near(axes[2], [0.0, -1.0, 0.0]);
    assert_eq!(*height, 50.0);
}

#[test]
fn a_mirrored_cone_keeps_its_wide_end_and_points_the_other_way() {
    let mut graph = Graph::default();
    let cone = cylinder(&mut graph, 10.0, 0.0, 20.0, AxisKey::Z);
    let cone = graph.add(Node::Mirror { input: cone, normal: numbers([0.0, 0.0, 1.0]) });
    let shapes = shapes_of(&graph, cone, ColliderKind::Pieces);
    let [CollisionShape::Cylinder { axes, radius_bottom, radius_top, .. }] = shapes.as_slice() else {
        panic!("{shapes:?}")
    };
    assert_near(axes[2], [0.0, 0.0, -1.0]);
    assert_eq!((*radius_bottom, *radius_top), (10.0, 0.0));
    let [x, y, z] = *axes;
    let handedness: f64 = (0..3)
        .map(|i| [x[1] * y[2] - x[2] * y[1], x[2] * y[0] - x[0] * y[2], x[0] * y[1] - x[1] * y[0]][i] * z[i])
        .sum();
    assert!((handedness - 1.0).abs() < 1e-9, "axes must form a rotation");
}

#[test]
fn a_squashed_sphere_and_an_intersection_become_single_hulls() {
    let mut graph = Graph::default();
    let ball = primitive(&mut graph, Primitive::Sphere { radius: numbers([10.0])[0] });
    let squashed = graph.add(Node::Scale { input: ball, factors: numbers([1.0, 1.0, 0.5]) });
    assert!(matches!(shapes_of(&graph, squashed, ColliderKind::Pieces).as_slice(), [CollisionShape::Convex { .. }]));

    let first = cuboid(&mut graph, [40.0, 40.0, 40.0]);
    let second = graph.add(Node::Rotate { input: first, degrees: numbers([0.0, 0.0, 45.0]), pivot: numbers([0.0; 3]) });
    let octagon = graph.add(Node::Intersect { first, second });
    assert!(matches!(shapes_of(&graph, octagon, ColliderKind::Pieces).as_slice(), [CollisionShape::Convex { .. }]));
}

#[test]
fn a_drilled_block_is_split_into_hulls_that_leave_the_hole_open() {
    let mut graph = Graph::default();
    let block = cuboid(&mut graph, [60.0, 60.0, 20.0]);
    let drill = cylinder(&mut graph, 12.0, 12.0, 30.0, AxisKey::Z);
    let drilled = graph.add(Node::Cut { target: block, tools: vec![drill] });
    let shapes = shapes_of(&graph, drilled, ColliderKind::Pieces);
    assert!(shapes.len() >= 3, "{} pieces", shapes.len());
    for shape in &shapes {
        let CollisionShape::Convex { positions, triangles } = shape else { panic!("{shape:?}") };
        assert!(!is_inside(positions, triangles, [0.0, 0.0, 0.0]), "a hull plugs the hole");
        assert!(
            positions
                .iter()
                .all(|point| point.iter().zip([30.0, 30.0, 10.0]).all(|(value, half)| value.abs() <= half + 0.5))
        );
    }
}

#[test]
fn hull_keeps_a_lone_primitive_exact_and_mesh_points_at_the_part_itself() {
    let mut graph = Graph::default();
    let drum = cylinder(&mut graph, 25.0, 25.0, 40.0, AxisKey::X);
    let drum = moved(&mut graph, drum, [5.0, 0.0, 0.0]);
    assert!(matches!(shapes_of(&graph, drum, ColliderKind::Hull).as_slice(), [CollisionShape::Cylinder { .. }]));
    let block = cuboid(&mut graph, [10.0, 10.0, 10.0]);
    let pair = graph.add(Node::Fuse { inputs: vec![drum, block] });
    assert!(matches!(shapes_of(&graph, pair, ColliderKind::Hull).as_slice(), [CollisionShape::Convex { .. }]));
    assert_eq!(shapes_of(&graph, pair, ColliderKind::Mesh), [CollisionShape::PartMesh]);
}

/// Whether `point` is inside the closed convex mesh (outward triangles).
fn is_inside(positions: &[[f64; 3]], triangles: &[[u32; 3]], point: [f64; 3]) -> bool {
    triangles.iter().all(|triangle| {
        let [a, b, c] = triangle.map(|index| positions[index as usize]);
        let edge = |from: [f64; 3], to: [f64; 3]| [0, 1, 2].map(|axis| to[axis] - from[axis]);
        let (u, v, w) = (edge(a, b), edge(a, c), edge(a, point));
        let normal = [u[1] * v[2] - u[2] * v[1], u[2] * v[0] - u[0] * v[2], u[0] * v[1] - u[1] * v[0]];
        (0..3).map(|axis| normal[axis] * w[axis]).sum::<f64>() < 0.0
    })
}
