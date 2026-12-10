//! Picks edges and faces of an exact shape by face name, with the shared selector grammar.

use crate::error::BrepError;
use crate::label::FaceLabel;
use crate::workshop::{BrepShape, Workshop};
use arris::topo::{Edge, Face};
use cincel_select::{FaceName, Selector};

fn name<'a>(label: &'a FaceLabel, text: &'a str) -> FaceName<'a> {
    FaceName { source: &label.source, text }
}

impl Workshop {
    pub(crate) fn select_edges(
        &self,
        operation: &'static str,
        shape: &BrepShape,
        selector: &str,
    ) -> Result<Vec<Edge>, BrepError> {
        let selector_terms = Selector::parse(selector);
        let edges = self.model.edges(shape.body).map_err(|error| BrepError::kernel(operation, error))?;
        let mut chosen = Vec::new();
        for edge in edges {
            let uses = self.model.edge_uses(edge.id).map_err(|error| BrepError::kernel(operation, error))?;
            let sides: Vec<&FaceLabel> = uses.iter().filter_map(|use_| shape.labels.get(&use_.face)).collect();
            // A seam is used twice by one face: it is not an edge anyone can see or round.
            let is_seam = uses.len() == 2 && uses[0].face == uses[1].face;
            if sides.len() != 2 || is_seam {
                continue;
            }
            let texts = [sides[0].text(), sides[1].text()];
            if selector_terms.picks_edge(name(sides[0], &texts[0]), name(sides[1], &texts[1])) {
                chosen.push(edge);
            }
        }
        if chosen.is_empty() {
            return Err(nothing_matched(operation, shape, selector));
        }
        Ok(chosen)
    }

    pub(crate) fn select_faces(
        &self,
        operation: &'static str,
        shape: &BrepShape,
        selector: &str,
    ) -> Result<Vec<Face>, BrepError> {
        let selector_terms = Selector::parse(selector);
        let faces = self.model.faces(shape.body).map_err(|error| BrepError::kernel(operation, error))?;
        let chosen: Vec<Face> = faces
            .into_iter()
            .filter(|face| {
                shape.labels.get(&face.id).is_some_and(|label| selector_terms.picks_face(name(label, &label.text())))
            })
            .collect();
        if chosen.is_empty() {
            return Err(nothing_matched(operation, shape, selector));
        }
        Ok(chosen)
    }
}

fn nothing_matched(operation: &'static str, shape: &BrepShape, selector: &str) -> BrepError {
    BrepError::Selection { operation, selector: selector.to_string(), available: shape.label_texts() }
}
