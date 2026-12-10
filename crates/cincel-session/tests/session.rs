//! A session answers with short deltas, flags silent mistakes and can go back in time.

use cincel_graph::{AxisKey, Node, NodeId, Number, Primitive, numbers};
use cincel_kernel::Resolution;
use cincel_scene::{Material, Units};
use cincel_session::{PartDeclaration, Session, SourceLines};

fn cube(session: &mut Session, name: &str, size: [f64; 3], at: [f64; 3]) -> NodeId {
    let graph = session.graph_mut();
    let shape = graph.add(Node::Primitive { shape: Primitive::Box { size: numbers(size) }, name: name.into() });
    graph.add(Node::Translate { input: shape, offset: numbers(at) })
}

fn hole(session: &mut Session, at: [f64; 3]) -> NodeId {
    let graph = session.graph_mut();
    let radius = Number(2.0);
    let shape = graph.add(Node::Primitive {
        shape: Primitive::Cylinder {
            radius_bottom: radius,
            radius_top: radius,
            height: Number(50.0),
            axis: AxisKey::Z,
        },
        name: "hole".into(),
    });
    graph.add(Node::Translate { input: shape, offset: numbers(at) })
}

fn part(name: &str, node: NodeId) -> PartDeclaration {
    PartDeclaration { name: name.into(), node, material: Material::default() }
}

#[test]
fn reports_deltas_contacts_and_warnings() {
    let mut session = Session::new(Units::Millimeter, Resolution::default());
    let body = cube(&mut session, "body", [40.0, 40.0, 20.0], [0.0, 0.0, 10.0]);
    let first = session.run(vec![part("body", body)], SourceLines::new(), Vec::new()).unwrap();
    assert!(first.starts_with("v0 ok"), "{first}");
    assert!(first.contains("+ body 40x40x20 at [0,0,10] vol 32000"), "{first}");

    let lid = cube(&mut session, "lid", [40.0, 40.0, 4.0], [0.0, 0.0, 22.0]);
    let missing = hole(&mut session, [100.0, 0.0, 0.0]);
    let drilled = session.graph_mut().add(Node::Cut { target: body, tools: vec![missing] });
    let lines = SourceLines::from([(missing, 7)]);
    let second = session.run(vec![part("body", drilled), part("lid", lid)], lines, Vec::new()).unwrap();
    assert!(second.lines().next().is_some_and(|header| header.contains("| +1 ~1 | ")), "{second}");
    assert!(second.contains("touch: body-lid\n"), "{second}");
    assert!(second.contains("warn L7: cut tool misses its target entirely"), "{second}");
    assert!(second.len() < 400, "report too long ({} chars): {second}", second.len());

    let third = session.run(vec![part("body", drilled), part("lid", lid)], SourceLines::new(), Vec::new()).unwrap();
    assert!(third.contains("=2"), "{third}");
    assert!(third.contains("(1 earlier warnings still apply)"), "{third}");
    assert!(!third.contains("contacts"), "unchanged parts are not re-measured: {third}");

    assert_eq!(session.undo().unwrap(), "at v1: body, lid");
    assert!(
        session.measure("lid", Some("body")).unwrap().contains("lid-body touch | body vs lid: x ov 40 y ov 40 z 0")
    );
    assert!(session.history_text().contains("*v1<-v0"), "{}", session.history_text());
    assert!(session.measure("nope", None).unwrap_err().message.contains("parts: body, lid"));
}

#[test]
fn duplicate_names_are_rejected() {
    let mut session = Session::new(Units::Millimeter, Resolution::default());
    let node = cube(&mut session, "a", [1.0, 1.0, 1.0], [0.0; 3]);
    let error = session.run(vec![part("a", node), part("a", node)], SourceLines::new(), Vec::new()).unwrap_err();
    assert!(error.message.contains("two parts are named `a`"), "{error}");
}

#[test]
fn many_new_parts_stay_within_the_reply_budget() {
    const PARTS: usize = 40;
    const REPLY_BUDGET_CHARACTERS: usize = 450;
    let mut session = Session::new(Units::Millimeter, Resolution::default());
    let mut parts: Vec<PartDeclaration> = (0..PARTS)
        .map(|index| {
            let node = cube(&mut session, "block", [2.0, 2.0, 2.0], [index as f64 * 10.0, 0.0, 0.0]);
            part(&format!("block_{index}"), node)
        })
        .collect();
    let base = cube(&mut session, "base", [40.0, 40.0, 20.0], [0.0, 100.0, 10.0]);
    let missing = hole(&mut session, [500.0, 500.0, 0.0]);
    let drilled = session.graph_mut().add(Node::Cut { target: base, tools: vec![missing] });
    parts.push(part("base", drilled));
    let report = session.run(parts, SourceLines::from([(missing, 3)]), Vec::new()).unwrap();
    assert!(report.len() <= REPLY_BUDGET_CHARACTERS, "report too long ({} chars): {report}", report.len());
    assert!(report.contains("more parts; measure them for facts"), "{report}");
    assert!(report.contains("warn L3: cut tool misses its target entirely"), "warnings are never dropped: {report}");
    assert!(report.contains(&format!("+{}", PARTS + 1)), "the header still counts every part: {report}");
}
