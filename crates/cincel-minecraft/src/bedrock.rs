//! Bedrock geometry (.geo.json, also read by GeckoLib on Java): one bone per part, cubes with a
//! minimum-corner origin in a block space centered on x and z and mirrored on x, per-face UVs in
//! texture pixels. Conversions follow Blockbench's Bedrock exporter: x mirrored with the pivot,
//! x and y angles negated, up and down faces sampled from their far corner.

use crate::face::Direction;
use crate::model::{Model, ModelElement};
use crate::numbers::{number, numbers};
use serde_json::{Map, Value, json};

const FORMAT_VERSION: &str = "1.12.0";
const BLOCK_CENTER: f64 = 8.0;
const PIXELS_PER_BLOCK: f64 = 16.0;

pub fn bedrock_geometry(model: &Model, part_names: &[String], identifier: &str) -> Value {
    let bones: Vec<Value> = part_names
        .iter()
        .enumerate()
        .map(|(part, name)| {
            let cubes: Vec<Value> = model.elements.iter().filter(|element| element.part == part).map(cube).collect();
            json!({ "name": name, "pivot": [0, 0, 0], "cubes": cubes })
        })
        .collect();
    let (width, height, middle) = visible_bounds(model);
    json!({
        "format_version": FORMAT_VERSION,
        "minecraft:geometry": [{
            "description": {
                "identifier": format!("geometry.{identifier}"),
                "texture_width": model.texture_side,
                "texture_height": model.texture_side,
                "visible_bounds_width": number(width),
                "visible_bounds_height": number(height),
                "visible_bounds_offset": [0, number(middle), 0],
            },
            "bones": bones,
        }],
    })
}

fn cube(element: &ModelElement) -> Value {
    let (from, to) = (element.element.from, element.element.to);
    let mut object = Map::new();
    object.insert("origin".into(), numbers([BLOCK_CENTER - to[0], from[1], from[2] - BLOCK_CENTER]));
    object.insert("size".into(), numbers([0, 1, 2].map(|axis| to[axis] - from[axis])));
    if let Some(rotation) = element.element.rotation {
        let [x, y, z] = rotation.degrees;
        object.insert(
            "pivot".into(),
            numbers([BLOCK_CENTER - rotation.origin[0], rotation.origin[1], rotation.origin[2] - BLOCK_CENTER]),
        );
        object.insert("rotation".into(), numbers([-x, -y, z]));
    }
    let mut faces = Map::new();
    for face in &element.faces {
        let [x, y, width, height] = face.texels.map(f64::from);
        let (uv, size) = match face.direction {
            Direction::Up | Direction::Down => ([x + width, y + height], [-width, -height]),
            _ => ([x, y], [width, height]),
        };
        faces.insert(face.direction.name().into(), json!({ "uv": numbers(uv), "uv_size": numbers(size) }));
    }
    object.insert("uv".into(), Value::Object(faces));
    Value::Object(object)
}

/// Width and height (in blocks) of the box the game keeps drawing the model in, and its middle.
fn visible_bounds(model: &Model) -> (f64, f64, f64) {
    let mut low = [f64::INFINITY; 3];
    let mut high = [f64::NEG_INFINITY; 3];
    for element in &model.elements {
        for axis in 0..3 {
            low[axis] = low[axis].min(element.element.from[axis]);
            high[axis] = high[axis].max(element.element.to[axis]);
        }
    }
    if model.elements.is_empty() {
        return (1.0, 1.0, 0.5);
    }
    let reach = [0, 2]
        .iter()
        .map(|axis| (low[*axis] - BLOCK_CENTER).abs().max((high[*axis] - BLOCK_CENTER).abs()))
        .fold(0.0, f64::max);
    let width = (2.0 * reach / PIXELS_PER_BLOCK).ceil() + 1.0;
    let height = ((high[1] - low[1].min(0.0)) / PIXELS_PER_BLOCK).ceil() + 1.0;
    (width, height, height / 2.0)
}
