//! End-to-end: TypeScript in, short report out, errors pointing at the right line.

use cincel_kernel::Resolution;
use cincel_scene::Units;
use cincel_scene::{PartSpec, Spec};
use cincel_script::{ErrorKind, run_script, run_script_with_spec};
use cincel_session::Session;

fn session() -> Session {
    Session::new(Units::Millimeter, Resolution::default())
}

const PLATE: &str = r##"
interface Hole { x: number; y: number }
const holes: Hole[] = [];
for (let i = 0; i < 4; i++) holes.push({ x: -15 + i * 10, y: 0 });
const plate: Shape = box(40, 20, 4);
const drilled = plate.cut(holes.map((h) => cylinder(2, 10).move(h.x, h.y, 0)));
part("plate", drilled, { color: "#888" });
"##;

#[test]
fn typescript_runs_and_reports() {
    let mut session = session();
    let report = run_script(&mut session, PLATE).unwrap();
    assert!(report.starts_with("v0 ok"), "{report}");
    assert!(report.contains("+ plate 40x20x4"), "{report}");
    assert!(report.contains("holes 4"), "{report}");
}

#[test]
fn rerunning_the_same_script_changes_nothing() {
    let mut session = session();
    run_script(&mut session, PLATE).unwrap();
    let again = run_script(&mut session, PLATE).unwrap();
    assert!(again.lines().next().is_some_and(|header| header.contains("| =1 | ")), "{again}");
}

#[test]
fn unknown_names_get_a_line_and_a_suggestion() {
    let mut session = session();
    let error =
        run_script(&mut session, "const a = box(1);\n\nconst b = cylindre(1, 2);\npart(\"a\", a);").unwrap_err();
    assert_eq!(error.kind, ErrorKind::Runtime);
    assert_eq!(error.line, Some(3), "{error}");
    assert_eq!(error.hint.as_deref(), Some("did you mean `cylinder`?"), "{error}");
}

#[test]
fn bad_geometry_points_at_the_line_that_made_it() {
    let mut session = session();
    let error = run_script(&mut session, "const a = box(1);\nconst b = box(2, -1, 3);\npart(\"b\", b);").unwrap_err();
    assert_eq!(error.kind, ErrorKind::Geometry);
    assert_eq!(error.line, Some(2), "{error}");
    assert!(error.message.contains("depth"), "{error}");
}

#[test]
fn nan_is_caught_at_the_call() {
    let mut session = session();
    let error = run_script(&mut session, "let size;\nconst a = box(size * 2);\npart(\"a\", a);").unwrap_err();
    assert_eq!(error.line, Some(2), "{error}");
    assert!(error.message.contains("NaN"), "{error}");
}

#[test]
fn endless_loops_are_stopped() {
    let mut session = session();
    let error = run_script(&mut session, "while (true) {}").unwrap_err();
    assert_eq!(error.kind, ErrorKind::Limit, "{error}");
}

#[test]
fn syntax_errors_report_their_line() {
    let mut session = session();
    let error = run_script(&mut session, "const a = box(1);\nconst = 3;").unwrap_err();
    assert_eq!(error.kind, ErrorKind::Syntax);
    assert_eq!(error.line, Some(2), "{error}");
}

#[test]
fn expectations_report_only_failures_with_lines() {
    let mut session = session();
    let script = "part(\"body\", box(60, 40, 20).move(0, 0, 10));\npart(\"lid\", box(60, 40, 4).move(0, 0, 23));\nexpect(\"lid\").size(60, 40, 4).touches(\"body\");\nexpect(\"body\").holes(0).apart(\"lid\");";
    let report = run_script(&mut session, script).unwrap();
    assert!(report.contains("checks 3/4 ok"), "{report}");
    assert!(report.contains("FAIL L3: lid-body gap 1 expected touch"), "{report}");
}

fn lantern_spec() -> Spec {
    let base = PartSpec {
        min: [Some(-40.0), Some(-40.0), Some(0.0)],
        max: [Some(40.0), Some(40.0), Some(10.0)],
        color: Some([122, 86, 64]),
    };
    let flat = PartSpec { min: [Some(-5.0), None, Some(10.0)], max: [Some(5.0), None, Some(20.0)], color: None };
    Spec::from([("base".to_string(), base), ("flat".to_string(), flat)])
}

#[test]
fn spec_builds_a_block_with_the_measured_numbers() {
    let script = "const s = spec(\"base\");
part(\"base\", box(...s.size).move(...s.center), { color: s.color });";
    let report = run_script_with_spec(&mut session(), script, &lantern_spec()).unwrap();
    assert!(report.contains("+ base 80x80x10 at [0,0,5]"), "{report}");
    let colors = "const s = spec(\"flat\");
print(spec(\"base\").color, s.color === undefined);
part(\"base\", box(1, 1, 1), { color: s.color });";
    let report = run_script_with_spec(&mut session(), colors, &lantern_spec()).unwrap();
    assert!(report.contains("#7a5640 true"), "{report}");
}

#[test]
fn spec_names_missing_parts_and_unknown_axes_fail_where_used() {
    let unknown = run_script_with_spec(&mut session(), "spec(\"roof\");", &lantern_spec()).unwrap_err().to_string();
    assert!(unknown.contains("base, flat"), "{unknown}");
    let script = "const s = spec(\"flat\");

part(\"flat\", box(...s.size));";
    let error = run_script_with_spec(&mut session(), script, &lantern_spec()).unwrap_err().to_string();
    assert!(error.starts_with("L3") && error.contains("spec axes"), "{error}");
}
