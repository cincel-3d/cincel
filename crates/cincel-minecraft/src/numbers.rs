//! Model numbers as JSON: rounded to what a pixel grid needs, so files stay readable and diffable.

use serde_json::{Value, json};

const DECIMALS: f64 = 10_000.0;

pub fn number(value: f64) -> Value {
    let rounded = (value * DECIMALS).round() / DECIMALS;
    let clean = if rounded == 0.0 { 0.0 } else { rounded };
    if clean.fract() == 0.0 && clean.abs() < 1e15 { json!(clean as i64) } else { json!(clean) }
}

pub fn numbers<const N: usize>(values: [f64; N]) -> Value {
    Value::Array(values.into_iter().map(number).collect())
}
