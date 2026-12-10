//! Expectations written in the script (`expect("lid").touches("body")`) and checked after the run,
//! so the agent builds and verifies in one call instead of spending a turn on `measure`.

use crate::contact_cache::ContactCache;
use crate::format::{length, point, size, volume};
use crate::history::PartState;
use cincel_kernel::{Contact, KernelError, Solid};
use std::sync::Arc;

#[derive(Debug, Clone, PartialEq)]
pub enum CheckKind {
    /// Bounding-box size; `tolerance` is absolute.
    Size([f64; 3]),
    /// Bounding-box center; `tolerance` is absolute.
    Center([f64; 3]),
    /// Volume; `tolerance` is relative.
    Volume(f64),
    Holes(i32),
    Bodies(usize),
    Touches(String),
    /// No shared volume with the other part (touching is fine).
    Apart(String),
}

#[derive(Debug, Clone, PartialEq)]
pub struct Check {
    pub part: String,
    pub kind: CheckKind,
    pub tolerance: f64,
    pub line: Option<u32>,
}

pub(crate) struct Lookup<'a> {
    pub parts: &'a [PartState],
    pub solids: &'a [Arc<Solid>],
}

impl Lookup<'_> {
    fn find(&self, name: &str) -> Result<(&PartState, &Solid), String> {
        let index = self.parts.iter().position(|part| part.name == name).ok_or_else(|| format!("no part `{name}`"))?;
        Ok((&self.parts[index], &self.solids[index]))
    }
}

/// `Ok(None)` when the expectation holds, `Ok(Some(why))` when it fails.
pub(crate) fn failure_of(
    check: &Check,
    lookup: &Lookup,
    contacts: &mut ContactCache,
) -> Result<Option<String>, KernelError> {
    let (part, solid) = match lookup.find(&check.part) {
        Ok(found) => found,
        Err(message) => return Ok(Some(message)),
    };
    let facts = &part.facts;
    let tolerance = check.tolerance;
    let name = &check.part;
    Ok(match &check.kind {
        CheckKind::Size(expected) => (!within(facts.size(), *expected, tolerance))
            .then(|| format!("{name} size {} expected {}", size(facts.size()), size(*expected))),
        CheckKind::Center(expected) => {
            let center = facts
                .bounds
                .map(|(low, high)| [0, 1, 2].map(|axis| (low[axis] + high[axis]) / 2.0))
                .unwrap_or([0.0; 3]);
            (!within(center, *expected, tolerance))
                .then(|| format!("{name} at {} expected {}", point(center), point(*expected)))
        }
        CheckKind::Volume(expected) => ((facts.volume - expected).abs() > tolerance * expected.abs())
            .then(|| format!("{name} vol {} expected {}", volume(facts.volume), volume(*expected))),
        CheckKind::Holes(expected) => {
            (facts.genus != *expected).then(|| format!("{name} holes {} expected {expected}", facts.genus))
        }
        CheckKind::Bodies(expected) => {
            (facts.bodies != *expected).then(|| format!("{name} bodies {} expected {expected}", facts.bodies))
        }
        CheckKind::Touches(other) => relation_failure((part, solid), other, lookup, contacts, true)?,
        CheckKind::Apart(other) => relation_failure((part, solid), other, lookup, contacts, false)?,
    })
}

fn relation_failure(
    (part, solid): (&PartState, &Solid),
    other: &str,
    lookup: &Lookup,
    contacts: &mut ContactCache,
    must_touch: bool,
) -> Result<Option<String>, KernelError> {
    let name = &part.name;
    let (other_part, other_solid) = match lookup.find(other) {
        Ok(found) => found,
        Err(message) => return Ok(Some(message)),
    };
    // Exact gaps beyond a tenth of the parts' size add nothing to a failed check but cost a full search.
    let search_radius = CHECK_GAP_RELATIVE * extent(solid).max(extent(other_solid));
    let contact = contacts.within((part.node, solid), (other_part.node, other_solid), search_radius)?;
    Ok(match (contact, must_touch) {
        (Contact::Touching, _) => None,
        (Contact::Separate { gap }, true) => Some(format!("{name}-{other} gap {} expected touch", length(gap))),
        (Contact::Far { at_least }, true) => Some(format!("{name}-{other} gap >{} expected touch", length(at_least))),
        (Contact::Overlapping { shared_volume }, true) => {
            Some(format!("{name}-{other} overlap {} expected touch", volume(shared_volume)))
        }
        (Contact::Overlapping { shared_volume }, false) => {
            Some(format!("{name}-{other} overlap {}", volume(shared_volume)))
        }
        (Contact::Separate { .. } | Contact::Far { .. }, false) => None,
    })
}

const CHECK_GAP_RELATIVE: f64 = 0.1;

fn extent(solid: &Solid) -> f64 {
    solid.bounds().map(|(low, high)| (0..3).map(|axis| high[axis] - low[axis]).fold(0.0, f64::max)).unwrap_or(0.0)
}

fn within(actual: [f64; 3], expected: [f64; 3], tolerance: f64) -> bool {
    (0..3).all(|axis| (actual[axis] - expected[axis]).abs() <= tolerance)
}
