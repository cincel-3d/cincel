//! Face names in B-rep: every face carries the primitive it came from and its role (`lid.top`),
//! and each operation's provenance record says which input face an output face continues.

use crate::error::BrepError;
use arris::topo::provenance::{Origin, Provenance, Relation, Role};
use arris::topo::{Body, EntityId, FaceId, Model};
use std::collections::HashMap;
use std::sync::Arc;

#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct FaceLabel {
    pub source: String,
    pub role: String,
}

impl FaceLabel {
    pub fn new(source: &str, role: &str) -> Self {
        Self { source: source.to_string(), role: role.to_string() }
    }

    /// `source.role`, the form scripts and reports use.
    pub fn text(&self) -> String {
        format!("{}.{}", self.source, self.role)
    }
}

pub type Labels = HashMap<FaceId, FaceLabel>;

/// How an operation names the faces it creates rather than continues.
pub(crate) struct Naming<'a> {
    /// The label of a face a primitive or sweep made from nothing.
    pub role: &'a dyn Fn(Role) -> Option<FaceLabel>,
    /// Role given to faces grown from an edge (a fillet's or chamfer's band).
    pub edge_role: &'a str,
    /// Appended to the role of a face generated from another face (a shell's inner wall),
    /// so it can be told from the outer face it copies.
    pub generated_suffix: Option<&'a str>,
}

impl Naming<'_> {
    pub(crate) fn plain() -> Naming<'static> {
        Naming { role: &|_| None, edge_role: "blend", generated_suffix: None }
    }
}

/// Labels for every face of `output`: kept faces keep theirs, the rest follow `record` back to
/// an input face, an input edge or a role.
pub(crate) fn carry(
    model: &Model,
    output: Body,
    inputs: &[&Labels],
    record: &Provenance,
    naming: &Naming,
) -> Result<Arc<Labels>, BrepError> {
    let lookup = |face: FaceId| inputs.iter().find_map(|labels| labels.get(&face));
    let faces = model.faces(output).map_err(|error| BrepError::kernel("label", error))?;
    let mut labels = Labels::with_capacity(faces.len());
    for (index, face) in faces.iter().enumerate() {
        let label = match lookup(face.id) {
            Some(kept) => kept.clone(),
            None => traced(model, origins_either_way(record, *face), &lookup, naming)
                .unwrap_or_else(|| FaceLabel { source: "?".into(), role: format!("face{index}") }),
        };
        labels.insert(face.id, label);
    }
    Ok(Arc::new(labels))
}

/// A record keys an entity by the orientation it was recorded with, which may be the opposite
/// of the one the body uses it in (a cylinder's bottom cap), so both are asked.
fn origins_either_way(record: &Provenance, face: arris::topo::Face) -> Vec<(Relation, Origin)> {
    let mut origins = record.origins(face.shape());
    origins.extend(record.origins(face.reversed().shape()));
    origins
}

fn traced<'a>(
    model: &Model,
    origins: Vec<(Relation, Origin)>,
    lookup: &impl Fn(FaceId) -> Option<&'a FaceLabel>,
    naming: &Naming,
) -> Option<FaceLabel> {
    // A face origin wins over an edge origin: a hole's wall continues the tool's face.
    let from_face = origins.iter().find_map(|(relation, origin)| match origin {
        Origin::Entity(shape) => match shape.id {
            EntityId::Face(face) => lookup(face).map(|label| suffixed(label, *relation, naming)),
            _ => None,
        },
        Origin::Role(_) => None,
    });
    from_face
        .or_else(|| {
            origins
                .iter()
                .find_map(|(_, origin)| if let Origin::Role(role) = origin { (naming.role)(*role) } else { None })
        })
        .or_else(|| {
            origins.iter().find_map(|(_, origin)| match origin {
                Origin::Entity(shape) => match shape.id {
                    EntityId::Edge(edge) => edge_source(model, edge, lookup)
                        .map(|source| FaceLabel { source, role: naming.edge_role.to_string() }),
                    _ => None,
                },
                Origin::Role(_) => None,
            })
        })
}

fn suffixed(label: &FaceLabel, relation: Relation, naming: &Naming) -> FaceLabel {
    match (relation, naming.generated_suffix) {
        (Relation::Generated, Some(suffix)) => {
            FaceLabel { source: label.source.clone(), role: format!("{}{suffix}", label.role) }
        }
        _ => label.clone(),
    }
}

/// The source of the first labeled face meeting `edge` in the input.
fn edge_source<'a>(
    model: &Model,
    edge: arris::topo::EdgeId,
    lookup: &impl Fn(FaceId) -> Option<&'a FaceLabel>,
) -> Option<String> {
    let uses = model.edge_uses(edge).ok()?;
    uses.iter().find_map(|use_| lookup(use_.face)).map(|label| label.source.clone())
}
