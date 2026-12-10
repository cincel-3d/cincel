//! STEP export of the current version: every part rebuilt exactly (B-rep), named and coloured, so a
//! CAD tool receives true cylinders and fillets instead of triangles.

use crate::error::SessionError;
use crate::session::Session;
use cincel_brep::{StepPart, StepUnit};
use cincel_scene::Units;

impl Session {
    /// The STEP text of every part; fails at the first line whose shape has no exact form.
    pub fn step(&mut self) -> Result<String, SessionError> {
        let parts = self.history.head().map(|version| version.parts.clone()).unwrap_or_default();
        if parts.is_empty() {
            return Err(SessionError::new("nothing to export yet: run a script first"));
        }
        let mut shapes = Vec::with_capacity(parts.len());
        for part in &parts {
            let shape = self.evaluator.exact(&self.graph, part.node).map_err(|error| {
                let mut located = self.located(error);
                located.message =
                    format!("STEP needs part `{}` exact: {}; GLB and STL still export it", part.name, located.message);
                located
            })?;
            shapes.push(shape);
        }
        let written: Vec<StepPart> = parts
            .iter()
            .zip(&shapes)
            .map(|(part, shape)| StepPart {
                name: &part.name,
                shape,
                color: [0, 1, 2].map(|channel| f64::from(part.material.base_color[channel])),
            })
            .collect();
        let unit = match self.units {
            Units::Millimeter => StepUnit::Millimetre,
            Units::Centimeter => StepUnit::Centimetre,
            Units::Meter => StepUnit::Metre,
            Units::Inch => StepUnit::Inch,
        };
        self.evaluator.workshop().step(&written, unit).map_err(|error| SessionError::new(error.to_string()))
    }
}
