//! Candidate production policy for Cincel booleans: the fast exact engine first, and the exact-rational
//! robust engine only when the exact result carries a zero-volume phantom (a flat double-sided sheet).

use manifold_rust::manifold::Manifold;
use manifold_rust::types::{BooleanEngine, OpType};

/// A boolean implementation under test; suites are written against this so policies compare fairly.
pub type BooleanFn = dyn Fn(&Manifold, &Manifold, OpType) -> Manifold;

/// Volume below which a connected component is a phantom, relative to the operands' bounding scale cubed.
const PHANTOM_RELATIVE_VOLUME: f64 = 1e-12;

pub fn engine(engine: BooleanEngine) -> impl Fn(&Manifold, &Manifold, OpType) -> Manifold {
    move |first: &Manifold, second: &Manifold, operation| first.boolean_with_engine(second, operation, engine)
}

pub fn exact_then_robust(first: &Manifold, second: &Manifold, operation: OpType) -> Manifold {
    let result = first.boolean_with_engine(second, operation, BooleanEngine::Exact);
    if has_phantom_component(&result, first, second) {
        return first.boolean_with_engine(second, operation, BooleanEngine::Robust);
    }
    result
}

fn has_phantom_component(result: &Manifold, first: &Manifold, second: &Manifold) -> bool {
    if result.is_empty() {
        return false;
    }
    let scale = bounding_scale(first).max(bounding_scale(second));
    let threshold = PHANTOM_RELATIVE_VOLUME * scale * scale * scale;
    result.decompose().iter().any(|component| component.volume().abs() <= threshold)
}

fn bounding_scale(solid: &Manifold) -> f64 {
    let bounds = solid.bounding_box();
    let size = bounds.max - bounds.min;
    size.x.abs().max(size.y.abs()).max(size.z.abs()).max(f64::MIN_POSITIVE)
}
