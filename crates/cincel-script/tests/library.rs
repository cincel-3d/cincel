//! The parametric parts library: standard dimensions come out right, pieces that go together touch
//! without overlapping, and a wrong size names the ones that exist.

use cincel_kernel::Resolution;
use cincel_scene::Units;
use cincel_script::run_script;
use cincel_session::Session;

fn run(script: &str) -> String {
    let mut session = Session::new(Units::Millimeter, Resolution::default());
    run_script(&mut session, script).unwrap()
}

/// The bounding-box size the report gives for `part`.
fn size(report: &str, part: &str) -> [f64; 3] {
    let line = report
        .lines()
        .find(|line| line.starts_with(&format!("+ {part} ")))
        .unwrap_or_else(|| panic!("no part {part}\n{report}"));
    let numbers: Vec<f64> = line.split_whitespace().nth(2).unwrap().split('x').map(|n| n.parse().unwrap()).collect();
    [numbers[0], numbers[1], numbers[2]]
}

fn close(actual: [f64; 3], expected: [f64; 3], tolerance: f64) -> bool {
    actual.iter().zip(expected).all(|(a, e)| (a - e).abs() <= tolerance)
}

#[test]
fn a_hex_bolt_has_iso_4017_head_and_length() {
    let report = run(r#"part("bolt", lib.bolt({ size: "M8", length: 30 }));"#);
    // M8: 13 across flats, so 13·2/√3 across corners; head 5.3 tall above a 30 shank.
    let corners = 13.0 * 2.0 / 3f64.sqrt();
    assert!(close(size(&report, "bolt"), [corners, 13.0, 35.3], 0.02), "{report}");
    assert!(!report.contains("warn"), "{report}");
}

#[test]
fn a_gear_reaches_its_tip_circle() {
    let report = run(r#"part("gear", lib.gear({ module: 2, teeth: 20, width: 6 }));"#);
    // Tip diameter = module × (teeth + 2).
    let [x, y, z] = size(&report, "gear");
    assert!((x - 44.0).abs() < 0.1 && (y - 44.0).abs() < 0.2 && (z - 6.0).abs() < 1e-6, "{report}");
}

#[test]
fn a_bearing_has_its_catalogue_size_and_one_ball_set() {
    let report = run(
        r#"const b = lib.bearing({ size: "6204" }); part("outer", b.outer); part("inner", b.inner); part("balls", b.balls);"#,
    );
    assert!(close(size(&report, "outer"), [47.0, 47.0, 14.0], 1e-3), "{report}");
    let balls = report.lines().find(|line| line.starts_with("+ balls")).unwrap();
    assert!(!balls.contains("bodies"), "the cage holds the balls together: {balls}");
    assert!(!report.contains("OVERLAP"), "{report}");
}

#[test]
fn props_fit_together_without_warnings() {
    let report = run(r#"
const box1 = lib.enclosure({ size: [80, 60, 40], corner: 6 });
part("body", box1.body); part("lid", box1.lid);
const barrel = lib.barrel({ height: 160, radius: 50 });
part("barrel", barrel.body.move(150, 0, 0)); part("hoops", barrel.hoops.move(150, 0, 0));
const door = lib.door();
part("door", door.leaf.move(-1500, 0, 0)); part("handle", door.handle.move(-1500, 0, 0));
"#);
    assert!(!report.contains("warn") && !report.contains("OVERLAP"), "{report}");
    let touching = report.lines().find_map(|line| line.strip_prefix("touch: ")).unwrap_or_default();
    for pair in ["body-lid", "barrel-hoops", "door-handle"] {
        assert!(touching.split(", ").any(|listed| listed == pair), "{pair}\n{report}");
    }
}

#[test]
fn an_unknown_size_lists_the_sizes_that_exist() {
    let mut session = Session::new(Units::Millimeter, Resolution::default());
    let error = run_script(&mut session, r#"part("x", lib.nut({ size: "M7" }));"#).unwrap_err().to_string();
    assert!(error.starts_with("L1") && error.contains("M6, M8"), "{error}");
}
