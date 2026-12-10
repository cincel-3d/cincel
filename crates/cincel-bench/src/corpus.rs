//! The scripts the engine measurements run: the repository's examples and library scenes, plus the
//! one-number edits an agent typically sends next.

pub const TURRET: &str = include_str!("../../../examples/torreta.ts");
pub const BOX: &str = include_str!("../../../examples/caja.ts");

pub const LIBRARY_SCENE: &str = include_str!("../../../bench/engine/scenes/hardware.ts");
pub const PROPS_SCENE: &str = include_str!("../../../bench/engine/scenes/props.ts");

/// A script and the edit an agent would send after it: `find` replaced by `template` with `{}`
/// filled by a number, so repeated edits can each use a value never computed before.
pub struct Edit {
    pub name: &'static str,
    pub script: &'static str,
    pub find: &'static str,
    pub template: &'static str,
    pub value: f64,
}

pub const EDITS: &[Edit] = &[
    Edit { name: "turret: radar dish size", script: TURRET, find: "sphere(6)", template: "sphere({})", value: 7.0 },
    Edit {
        name: "turret: barrel length",
        script: TURRET,
        find: "cylinder(4, 70",
        template: "cylinder(4, {}",
        value: 76.0,
    },
    Edit {
        name: "box: lid thickness",
        script: BOX,
        find: "box(width, depth, 3)",
        template: "box(width, depth, {})",
        value: 4.0,
    },
];

pub const SCRIPTS: &[(&str, &str)] =
    &[("turret", TURRET), ("box", BOX), ("hardware", LIBRARY_SCENE), ("props", PROPS_SCENE)];

/// The source with the edit's number set to `value`; panics if the corpus edit no longer matches
/// its script (a corpus bug).
pub fn edited_to(edit: &Edit, value: f64) -> String {
    assert!(edit.script.contains(edit.find), "corpus edit `{}` no longer matches its script", edit.name);
    edit.script.replacen(edit.find, &edit.template.replace("{}", &value.to_string()), 1)
}

pub fn edited(edit: &Edit) -> String {
    edited_to(edit, edit.value)
}
