//! Fillets, chamfers and shells: the finishing operations that need exact geometry. Edges and
//! faces are chosen by name (see `select`); new faces are named after their source (`lid.fillet`).

use crate::error::{BrepError, require_positive};
use crate::label::Naming;
use crate::workshop::{BrepShape, UNLIMITED, Workshop};
use arris::ops::{ShellSide, chamfer, fillet, shell};

impl Workshop {
    pub fn filleted(&mut self, shape: &BrepShape, selector: &str, radius: f64) -> Result<BrepShape, BrepError> {
        require_positive("fillet", "radius", radius)?;
        let edges = self.select_edges("fillet", shape, selector)?;
        let result = fillet(&mut self.model, shape.body, &edges, radius, &UNLIMITED);
        self.finish("fillet", result, &[shape], &Naming { edge_role: "fillet", ..Naming::plain() })
    }

    pub fn chamfered(&mut self, shape: &BrepShape, selector: &str, distance: f64) -> Result<BrepShape, BrepError> {
        require_positive("chamfer", "distance", distance)?;
        let edges = self.select_edges("chamfer", shape, selector)?;
        let result = chamfer(&mut self.model, shape.body, &edges, distance, &UNLIMITED);
        self.finish("chamfer", result, &[shape], &Naming { edge_role: "chamfer", ..Naming::plain() })
    }

    /// Hollows the shape to walls of `thickness`, removing the faces `openings` names (none: a
    /// closed cavity). Inner walls are named after the outer face they follow, with `_inner`.
    pub fn shelled(
        &mut self,
        shape: &BrepShape,
        openings: Option<&str>,
        thickness: f64,
        outward: bool,
    ) -> Result<BrepShape, BrepError> {
        require_positive("shell", "thickness", thickness)?;
        let faces = match openings {
            Some(selector) => self.select_faces("shell", shape, selector)?,
            None => Vec::new(),
        };
        let side = if outward { ShellSide::Outward } else { ShellSide::Inward };
        let result = shell(&mut self.model, shape.body, &faces, thickness, side, &UNLIMITED);
        self.finish("shell", result, &[shape], &Naming { generated_suffix: Some("_inner"), ..Naming::plain() })
    }
}
