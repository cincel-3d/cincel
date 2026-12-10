//! STEP AP214 export: each part one named, coloured product, with exact analytic surfaces.

use crate::error::BrepError;
use crate::workshop::{BrepShape, UNLIMITED, Workshop};
use arris::io::step::{LengthUnit, Occurrence, ProductTree, Rgb, WriteOptions, write_products_with};
use arris::math::Isometry;

/// The length unit the file declares; coordinates are written as modeled, never converted.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StepUnit {
    Millimetre,
    Centimetre,
    Metre,
    Inch,
}

/// One part to write: its name, its shape and its colour (0–1 per channel).
pub struct StepPart<'a> {
    pub name: &'a str,
    pub shape: &'a BrepShape,
    pub color: [f64; 3],
}

impl Workshop {
    /// The parts as one STEP file declaring `unit`, the unit the script modeled in.
    pub fn step(&self, parts: &[StepPart], unit: StepUnit) -> Result<String, BrepError> {
        let bodies: Vec<_> = parts.iter().map(|part| part.shape.body).collect();
        let roots = parts
            .iter()
            .enumerate()
            .map(|(index, part)| Occurrence {
                product: None,
                name: part.name.to_string(),
                placement: Ok(Isometry::identity()),
                colour: Some(Rgb(part.color)),
                solids: vec![index],
                children: Vec::new(),
            })
            .collect();
        let tree = ProductTree { roots, faces: Vec::new() };
        let length_unit = match unit {
            StepUnit::Millimetre => LengthUnit::Millimetre,
            StepUnit::Centimetre => LengthUnit::Centimetre,
            StepUnit::Metre => LengthUnit::Metre,
            StepUnit::Inch => LengthUnit::Inch,
        };
        let options = WriteOptions { length_unit };
        write_products_with(&self.model, &bodies, &tree, &options, &UNLIMITED)
            .map_err(|error| BrepError::kernel("step", error))
    }
}
