//! Contacts between parts, remembered by graph node. Graph nodes are hash-consed, so a part whose
//! script did not change keeps its node and its contacts: re-running after a one-number edit
//! measures only the pairs that involve the edited part.

use cincel_graph::NodeId;
use cincel_kernel::{Contact, KernelError, Solid, contact_within};
use std::collections::{HashMap, HashSet};

#[derive(Debug, Default)]
pub(crate) struct ContactCache {
    known: HashMap<(NodeId, NodeId, u64), Contact>,
}

impl ContactCache {
    /// The contact of two parts searched up to `radius`; symmetric, so the pair is stored once.
    pub fn within(
        &mut self,
        first: (NodeId, &Solid),
        second: (NodeId, &Solid),
        radius: f64,
    ) -> Result<Contact, KernelError> {
        let key = if first.0 <= second.0 {
            (first.0, second.0, radius.to_bits())
        } else {
            (second.0, first.0, radius.to_bits())
        };
        if let Some(contact) = self.known.get(&key) {
            return Ok(*contact);
        }
        let contact = contact_within(first.1, second.1, radius)?;
        self.known.insert(key, contact);
        Ok(contact)
    }

    /// Forgets pairs with a node no current part uses, so the cache never outgrows the model.
    pub fn keep_only(&mut self, live: &HashSet<NodeId>) {
        self.known.retain(|(first, second, _), _| live.contains(first) && live.contains(second));
    }
}
