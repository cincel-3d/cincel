//! Meshing of field (signed-distance) nodes: the grid cell comes from the script or from the
//! field's size, and the bounds get a margin so the surface never touches the sampled box.

use crate::evaluate::Evaluator;
use crate::number::Number;
use cincel_field::{Bounds, Field, Program};
use cincel_kernel::{KernelError, Solid, finest_implicit_cell};

/// Default cells across the field's largest side: smooth to the eye at game and print scale.
const DEFAULT_CELLS_ACROSS: f64 = 100.0;
/// Empty cells kept around the bounds, so the sampled box never clips the surface.
const MARGIN_CELLS: f64 = 2.0;
const OPERATION: &str = "field";

impl Evaluator {
    pub(crate) fn implicit(&self, field: &Field, name: &str, cell: Option<Number>) -> Result<Solid, KernelError> {
        field.validate().map_err(|message| KernelError::Refused {
            operation: OPERATION,
            message: format!("{OPERATION}: {message}"),
        })?;
        let bounds = Bounds::of(field);
        if bounds.is_empty() {
            return Err(KernelError::Refused {
                operation: OPERATION,
                message: format!("{OPERATION}: the field encloses nothing"),
            });
        }
        let size = bounds.size();
        let cell = match cell {
            Some(cell) => cell.0,
            None => {
                let largest = size.iter().copied().fold(0.0, f64::max);
                (largest / DEFAULT_CELLS_ACROSS).max(finest_implicit_cell(bounds.grown(largest / 25.0).size()))
            }
        };
        if !(cell > 0.0 && cell.is_finite()) {
            return Err(KernelError::InvalidParameter {
                operation: OPERATION,
                parameter: "cell",
                value: cell.to_string(),
                expected: "a positive size",
            });
        }
        let sampled = bounds.grown(cell * MARGIN_CELLS);
        let program = Program::new(field);
        let deviation = self.resolution.max_chord_error;
        Solid::from_implicit(
            OPERATION,
            name,
            |point| program.distance(point),
            sampled.min,
            sampled.max,
            cell,
            deviation,
        )
    }
}
