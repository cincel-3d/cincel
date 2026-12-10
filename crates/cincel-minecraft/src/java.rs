//! Java Edition block or item model JSON (assets/<namespace>/models/...), per minecraft.wiki
//! "Model": elements with from/to, one rotation (axis + angle, or x/y/z since 1.21.11) and six
//! faces sampling texture `#0`.

use crate::model::{Model, ModelElement};
use crate::numbers::{number, numbers};
use serde_json::{Map, Value, json};

/// The model JSON; `texture` is a resource id such as `mymod:block/lantern`. Block models let a
/// full neighbor hide faces on the block's sides (cullface); item models never cull.
pub fn java_model(model: &Model, part_names: &[String], texture: &str, is_block: bool) -> Value {
    let elements: Vec<Value> =
        model.elements.iter().map(|element| java_element(model, element, part_names, is_block)).collect();
    json!({
        "credit": "Made with Cincel",
        "texture_size": [model.texture_side, model.texture_side],
        "textures": { "0": texture, "particle": texture },
        "elements": elements,
    })
}

fn java_element(model: &Model, element: &ModelElement, part_names: &[String], is_block: bool) -> Value {
    let mut object = Map::new();
    object.insert("name".into(), json!(part_names[element.part]));
    object.insert("from".into(), numbers(element.element.from));
    object.insert("to".into(), numbers(element.element.to));
    if let Some(rotation) = element.element.rotation {
        let value = match rotation.single_axis() {
            Some((axis, angle)) => {
                json!({ "angle": number(angle), "axis": axis.name(), "origin": numbers(rotation.origin) })
            }
            None => {
                let [x, y, z] = rotation.degrees;
                json!({ "x": number(x), "y": number(y), "z": number(z), "origin": numbers(rotation.origin) })
            }
        };
        object.insert("rotation".into(), value);
    }
    let mut faces = Map::new();
    for face in &element.faces {
        let mut entry = Map::new();
        entry.insert("uv".into(), numbers(face.uv(model.texture_side)));
        entry.insert("texture".into(), json!("#0"));
        if is_block && face.on_block_side {
            entry.insert("cullface".into(), json!(face.direction.name()));
        }
        faces.insert(face.direction.name().into(), Value::Object(entry));
    }
    object.insert("faces".into(), Value::Object(faces));
    Value::Object(object)
}

/// The item model definition (assets/<namespace>/items/<name>.json, 1.21.4+) that shows `model`.
pub fn item_definition(model: &str) -> Value {
    json!({ "model": { "type": "minecraft:model", "model": model } })
}
