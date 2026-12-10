//! Spatial relations between parts after a run. Only pairs involving a changed part are measured,
//! so a big scene stays cheap to edit.

use crate::contact_cache::ContactCache;
use crate::history::PartState;
use cincel_kernel::{Contact, KernelError, Solid};

/// Gaps smaller than this fraction of the smaller part look like failed attempts to touch.
const NEAR_GAP_RELATIVE: f64 = 0.02;

#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Relation {
    Overlap { shared_volume: f64 },
    Touch,
    NearGap { gap: f64 },
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct PairRelation {
    pub first: String,
    pub second: String,
    pub relation: Relation,
}

pub(crate) fn relations(
    parts: &[PartState],
    solids: &[std::sync::Arc<Solid>],
    changed: &[bool],
    contacts: &mut ContactCache,
) -> Result<Vec<PairRelation>, KernelError> {
    let mut found = Vec::new();
    for first in 0..parts.len() {
        for second in first + 1..parts.len() {
            if !(changed[first] || changed[second]) {
                continue;
            }
            if let Some(relation) =
                relation_of((&parts[first], &solids[first]), (&parts[second], &solids[second]), contacts)?
            {
                found.push(PairRelation {
                    first: parts[first].name.clone(),
                    second: parts[second].name.clone(),
                    relation,
                });
            }
        }
    }
    Ok(found)
}

fn relation_of(
    (first, first_solid): (&PartState, &Solid),
    (second, second_solid): (&PartState, &Solid),
    contacts: &mut ContactCache,
) -> Result<Option<Relation>, KernelError> {
    let near_gap = NEAR_GAP_RELATIVE * part_size(first).min(part_size(second));
    Ok(match contacts.within((first.node, first_solid), (second.node, second_solid), near_gap)? {
        Contact::Overlapping { shared_volume } => Some(Relation::Overlap { shared_volume }),
        Contact::Touching => Some(Relation::Touch),
        Contact::Separate { gap } => Some(Relation::NearGap { gap }),
        Contact::Far { .. } => None,
    })
}

fn part_size(part: &PartState) -> f64 {
    let size = part.facts.size();
    size[0].max(size[1]).max(size[2])
}
