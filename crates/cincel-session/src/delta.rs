//! What changed between two versions, part by part. Nodes are hash-consed, so an unchanged node id
//! means unchanged geometry and no measuring is needed.

use crate::history::PartState;

pub(crate) enum PartChange<'a> {
    Added(&'a PartState),
    Removed(&'a PartState),
    Changed { before: &'a PartState, after: &'a PartState },
}

pub(crate) fn diff<'a>(before: &'a [PartState], after: &'a [PartState]) -> Vec<PartChange<'a>> {
    let find = |parts: &'a [PartState], name: &str| parts.iter().find(|part| part.name == name);
    let mut changes = Vec::new();
    for part in after {
        match find(before, &part.name) {
            None => changes.push(PartChange::Added(part)),
            Some(old) if old.node != part.node || old.material != part.material => {
                changes.push(PartChange::Changed { before: old, after: part });
            }
            Some(_) => {}
        }
    }
    changes.extend(before.iter().filter(|part| find(after, &part.name).is_none()).map(PartChange::Removed));
    changes
}

pub(crate) fn is_changed(before: &[PartState], part: &PartState) -> bool {
    !before.iter().any(|old| old.name == part.name && old.node == part.node)
}
