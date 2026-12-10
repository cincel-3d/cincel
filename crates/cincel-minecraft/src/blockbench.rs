//! Blockbench project (.bbmodel, format 5.0, Java block model) with the texture embedded, so the
//! model opens ready to edit: elements carry their part's name, UVs are in texture pixels.

use crate::model::Model;
use crate::numbers::numbers;
use base64::Engine;
use serde_json::{Map, Value, json};

const FORMAT_VERSION: &str = "5.0";

pub fn blockbench_project(model: &Model, part_names: &[String], name: &str, png: &[u8]) -> Value {
    let elements: Vec<Value> = model
        .elements
        .iter()
        .enumerate()
        .map(|(index, element)| {
            let mut object = Map::new();
            object.insert("name".into(), json!(part_names[element.part]));
            object.insert("type".into(), json!("cube"));
            object.insert("uuid".into(), json!(uuid(index as u64)));
            object.insert("from".into(), numbers(element.element.from));
            object.insert("to".into(), numbers(element.element.to));
            let center = [0, 1, 2].map(|axis| (element.element.from[axis] + element.element.to[axis]) / 2.0);
            let (origin, degrees) =
                element.element.rotation.map_or((center, [0.0; 3]), |rotation| (rotation.origin, rotation.degrees));
            object.insert("origin".into(), numbers(origin));
            if element.element.rotation.is_some() {
                object.insert("rotation".into(), numbers(degrees));
            }
            object.insert("autouv".into(), json!(0));
            let faces: Map<String, Value> = element
                .faces
                .iter()
                .map(|face| {
                    let [x, y, width, height] = face.texels.map(f64::from);
                    (
                        face.direction.name().to_owned(),
                        json!({ "uv": numbers([x, y, x + width, y + height]), "texture": 0 }),
                    )
                })
                .collect();
            object.insert("faces".into(), Value::Object(faces));
            Value::Object(object)
        })
        .collect();
    let outliner: Vec<Value> = (0..model.elements.len()).map(|index| json!(uuid(index as u64))).collect();
    let source = format!("data:image/png;base64,{}", base64::engine::general_purpose::STANDARD.encode(png));
    json!({
        "meta": { "format_version": FORMAT_VERSION, "model_format": "java_block", "box_uv": false },
        "name": name,
        "resolution": { "width": model.texture_side, "height": model.texture_side },
        "elements": elements,
        "groups": [],
        "outliner": outliner,
        "textures": [{
            "name": format!("{name}.png"),
            "uuid": uuid(u64::MAX),
            "width": model.texture_side,
            "height": model.texture_side,
            "internal": true,
            "source": source,
        }],
    })
}

/// A fixed, well-formed UUID per element so the same model always writes the same file.
fn uuid(index: u64) -> String {
    format!("00000000-0000-4000-8000-{:012x}", index & 0xffff_ffff_ffff)
}
