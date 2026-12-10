//! How two parts relate in space: overlapping, touching or separated by a gap. Placement is what
//! agents get wrong most often, so every run reports this for the parts it changed.

use crate::boolean::shared_volume;
use crate::error::KernelError;
use crate::solid::Solid;

/// Shared volume below this fraction of the smaller part's volume counts as touching, not overlap.
const OVERLAP_RELATIVE_VOLUME: f64 = 1e-9;
/// Gaps below this fraction of the larger part's size count as touching.
const TOUCH_RELATIVE_GAP: f64 = 1e-7;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Contact {
    Overlapping {
        shared_volume: f64,
    },
    Touching,
    Separate {
        gap: f64,
    },
    /// Farther apart than the search radius asked for; `at_least` is a lower bound.
    Far {
        at_least: f64,
    },
}

/// Exact relation, including the exact gap however far apart the parts are.
pub fn contact_between(first: &Solid, second: &Solid) -> Result<Contact, KernelError> {
    contact_within(first, second, f64::INFINITY)
}

/// Like `contact_between`, but gaps of `search_radius` or more are only reported as `Far`: exact
/// distances between far parts cost a full mesh-to-mesh search that run reports do not need.
pub fn contact_within(first: &Solid, second: &Solid, search_radius: f64) -> Result<Contact, KernelError> {
    let (Some(bounds_first), Some(bounds_second)) = (first.bounds(), second.bounds()) else {
        return Ok(Contact::Separate { gap: f64::INFINITY });
    };
    let scale = largest_extent(bounds_first).max(largest_extent(bounds_second));
    let touch_gap = TOUCH_RELATIVE_GAP * scale;
    let box_gap = box_distance(bounds_first, bounds_second);
    if box_gap >= search_radius {
        return Ok(Contact::Far { at_least: box_gap });
    }
    let limit = search_radius.min(box_gap + 2.0 * scale);
    if box_gap > touch_gap {
        let gap = exact_gap(first, second, box_gap, limit);
        return Ok(if gap >= search_radius { Contact::Far { at_least: gap } } else { Contact::Separate { gap } });
    }
    let shared_volume = shared_volume(first, second)?;
    if shared_volume > OVERLAP_RELATIVE_VOLUME * first.volume().min(second.volume()) {
        return Ok(Contact::Overlapping { shared_volume });
    }
    let gap = exact_gap(first, second, touch_gap, limit);
    if gap <= touch_gap {
        return Ok(Contact::Touching);
    }
    Ok(if gap >= search_radius { Contact::Far { at_least: gap } } else { Contact::Separate { gap } })
}

/// Growth of the search radius between attempts.
const SEARCH_GROWTH: f64 = 4.0;

/// Smallest surface distance, searched in growing radii from `at_least`. Manifold's cost grows with
/// the number of triangle pairs inside the radius, so a radius as large as the model compares
/// millions of pairs for touching parts; starting small finds contacts almost for free.
fn exact_gap(first: &Solid, second: &Solid, at_least: f64, limit: f64) -> f64 {
    let mut search = (at_least * 2.0).max(f64::MIN_POSITIVE);
    loop {
        let gap = first.manifold().min_gap(second.manifold(), search);
        if gap < search || search >= limit {
            return gap.min(limit);
        }
        search = (search * SEARCH_GROWTH).min(limit);
    }
}

fn largest_extent(bounds: ([f64; 3], [f64; 3])) -> f64 {
    (0..3).map(|axis| bounds.1[axis] - bounds.0[axis]).fold(0.0, f64::max)
}

fn box_distance(first: ([f64; 3], [f64; 3]), second: ([f64; 3], [f64; 3])) -> f64 {
    let squared: f64 = (0..3)
        .map(|axis| {
            let separation = (second.0[axis] - first.1[axis]).max(first.0[axis] - second.1[axis]).max(0.0);
            separation * separation
        })
        .sum();
    squared.sqrt()
}
