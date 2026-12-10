//! The arris model every B-rep shape of a session lives in, and the shape handle the graph caches:
//! a body plus the names of its faces.

use crate::error::BrepError;
use crate::label::{FaceLabel, Labels, Naming, carry};
use arris::Control;
use arris::geom::Surface;
use arris::topo::provenance::Provenance;
use arris::topo::{Body, FaceId, Model};
use std::sync::Arc;

/// No poll and no step budget: an operation runs to its end or refuses.
pub(crate) const UNLIMITED: Control<'static> = Control::NONE;

#[derive(Debug, Clone)]
pub struct BrepShape {
    pub(crate) body: Body,
    pub(crate) labels: Arc<Labels>,
}

impl BrepShape {
    /// Every distinct `source.role` on the shape, sorted.
    pub fn label_texts(&self) -> Vec<String> {
        let mut texts: Vec<String> = self.labels.values().map(FaceLabel::text).collect();
        texts.sort();
        texts.dedup();
        texts
    }
}

#[derive(Default)]
pub struct Workshop {
    pub(crate) model: Model,
}

/// arris names faces by id (`+f71`); the agent knows them by name, so each id an input labels is
/// followed by its name: `+f71 (vase.side)`.
fn named_faces(message: &str, inputs: &[&BrepShape]) -> String {
    let mut named = String::with_capacity(message.len());
    let mut rest = message;
    while let Some(start) = rest.find(['+', '-']) {
        named.push_str(&rest[..start]);
        let after = &rest[start + 1..];
        let digits =
            after.strip_prefix('f').map(|tail| tail.chars().take_while(char::is_ascii_digit).count()).unwrap_or(0);
        if digits == 0 {
            named.push_str(&rest[start..start + 1]);
            rest = after;
            continue;
        }
        let token = &rest[start..start + 2 + digits];
        named.push_str(token);
        let index: u32 = after[1..1 + digits].parse().unwrap_or(u32::MAX);
        let label = inputs.iter().find_map(|shape| {
            shape.labels.iter().find(|(face, _)| face.index() == index).map(|(_, label)| label.text())
        });
        if let Some(label) = label {
            named.push_str(&format!(" ({label})"));
        }
        rest = &rest[start + 2 + digits..];
    }
    named.push_str(rest);
    named
}

impl Workshop {
    pub fn model(&self) -> &Model {
        &self.model
    }

    /// Wraps an operation's result, naming each output face from its inputs and the record.
    pub(crate) fn finish(
        &self,
        operation: &'static str,
        result: Result<(Body, Provenance), arris::ops::OpError>,
        inputs: &[&BrepShape],
        naming: &Naming,
    ) -> Result<BrepShape, BrepError> {
        let (body, record) = result
            .map_err(|error| BrepError::Kernel { operation, message: named_faces(&error.to_string(), inputs) })?;
        let input_labels: Vec<&Labels> = inputs.iter().map(|shape| shape.labels.as_ref()).collect();
        let labels = carry(&self.model, body, &input_labels, &record, naming)?;
        Ok(BrepShape { body, labels })
    }

    /// Planar faces get hard edges; every curved face is shaded smooth.
    pub(crate) fn is_curved(&self, face: FaceId) -> bool {
        let Ok(entity) = self.model.face(face) else { return false };
        !matches!(self.model.surface(entity.surface()), Ok(Surface::Plane { .. }))
    }

    /// Exact volume, for tests and `expect().volume` on exact parts.
    pub fn volume(&self, shape: &BrepShape) -> Result<f64, BrepError> {
        arris::ops::measure::mass_properties(&self.model, shape.body, &UNLIMITED)
            .map(|properties| properties.volume)
            .map_err(|error| BrepError::kernel("volume", error))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use arris::topo::{Body, BodyId};

    #[test]
    fn face_ids_in_messages_gain_their_names() {
        let labels: Labels = [(FaceId::new(71, 0), FaceLabel::new("vase", "side"))].into_iter().collect();
        let shape = BrepShape { body: Body::forward(BodyId::new(0, 0)), labels: Arc::new(labels) };
        let named = named_faces("no exact offset (+f71); see -f3 and a-b", &[&shape]);
        assert_eq!(named, "no exact offset (+f71 (vase.side)); see -f3 and a-b");
    }
}
