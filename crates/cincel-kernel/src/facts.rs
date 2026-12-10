//! Measured facts about a solid, the numbers an agent reads instead of looking at pictures.

use manifold_rust::manifold::Manifold;

#[derive(Debug, Clone, PartialEq)]
pub struct SolidFacts {
    pub volume: f64,
    pub surface_area: f64,
    /// Axis-aligned bounds; `None` for an empty solid.
    pub bounds: Option<([f64; 3], [f64; 3])>,
    pub triangles: usize,
    /// Number of through-holes (handles) of the whole solid.
    pub genus: i32,
    /// Disconnected pieces; more than one usually means a cut split the part.
    pub bodies: usize,
}

impl SolidFacts {
    pub(crate) fn of(manifold: &Manifold) -> Self {
        let bounds = (!manifold.is_empty()).then(|| {
            let box_bounds = manifold.bounding_box();
            (
                [box_bounds.min.x, box_bounds.min.y, box_bounds.min.z],
                [box_bounds.max.x, box_bounds.max.y, box_bounds.max.z],
            )
        });
        let bodies = if manifold.is_empty() { 0 } else { manifold.decompose().len() };
        Self {
            volume: manifold.volume(),
            surface_area: manifold.surface_area(),
            bounds,
            triangles: manifold.num_tri(),
            // Genus is per connected surface; summed over bodies it would count each extra body as -1.
            genus: manifold.genus() + bodies.saturating_sub(1) as i32,
            bodies,
        }
    }

    pub fn size(&self) -> [f64; 3] {
        self.bounds.map(|(minimum, maximum)| [0, 1, 2].map(|axis| maximum[axis] - minimum[axis])).unwrap_or([0.0; 3])
    }
}
