//! Booleans with Cincel's policy, measured in phase 0: the fast exact engine first, and the
//! exact-rational robust engine only when the exact result is unusable (kernel error or a
//! zero-volume phantom sheet). Many operands are combined in a balanced tree, never one by one,
//! because sequential cuts rescan the whole mesh each time (17.9 s vs 0.6 s for 400 holes).

use crate::error::KernelError;
use crate::labels::LabelTable;
use crate::solid::Solid;
use manifold_rust::manifold::Manifold;
use manifold_rust::types::{BooleanEngine, Error as ManifoldStatus, OpType};
use std::sync::Arc;

mod grouping;

/// A component whose volume is below this fraction of the operands' scale cubed is a phantom.
const PHANTOM_RELATIVE_VOLUME: f64 = 1e-12;

pub fn cut_many(target: &Solid, tools: &[Solid]) -> Result<Solid, KernelError> {
    if tools.is_empty() {
        return Ok(target.clone());
    }
    let cutter = fuse_many(tools)?;
    combine("cut", target, &cutter, OpType::Subtract)
}

pub fn intersect(first: &Solid, second: &Solid) -> Result<Solid, KernelError> {
    combine("intersect", first, second, OpType::Intersect)
}

/// Unions any number of solids: disjoint clusters are composed for free, overlapping
/// ones are fused pairwise in a balanced tree.
pub fn fuse_many(solids: &[Solid]) -> Result<Solid, KernelError> {
    let mut clusters = Vec::new();
    for cluster in grouping::overlap_clusters(solids) {
        clusters.push(fuse_tree(cluster.into_iter().map(|index| solids[index].clone()).collect())?);
    }
    Ok(compose(&clusters))
}

fn fuse_tree(mut level: Vec<Solid>) -> Result<Solid, KernelError> {
    while level.len() > 1 {
        let mut next = Vec::with_capacity(level.len().div_ceil(2));
        for pair in level.chunks(2) {
            next.push(match pair {
                [first, second] => combine("fuse", first, second, OpType::Add)?,
                [single] => single.clone(),
                _ => unreachable!("chunks(2) yields one or two items"),
            });
        }
        level = next;
    }
    Ok(level.pop().unwrap_or_else(Solid::empty))
}

fn compose(solids: &[Solid]) -> Solid {
    if let [single] = solids {
        return single.clone();
    }
    let manifolds: Vec<Manifold> = solids.iter().map(|solid| solid.manifold().clone()).collect();
    Solid::from_parts(Manifold::compose(&manifolds), merged_labels(solids))
}

fn combine(operation: &'static str, first: &Solid, second: &Solid, kind: OpType) -> Result<Solid, KernelError> {
    let exact = first.manifold().boolean_with_engine(second.manifold(), kind, BooleanEngine::Exact);
    let result = if exact.status() == ManifoldStatus::NoError && !has_phantom(&exact, first, second) {
        exact
    } else {
        first.manifold().boolean_with_engine(second.manifold(), kind, BooleanEngine::Robust)
    };
    if result.status() != ManifoldStatus::NoError {
        return Err(KernelError::KernelFailure { operation, status: format!("{:?}", result.status()) });
    }
    Ok(Solid::from_parts(result, merged_labels(&[first.clone(), second.clone()])))
}

/// Volume shared by two solids. Phantom sheets from the exact engine have zero volume, so they
/// cannot distort this number and the slow robust rerun is only needed if the exact engine fails.
pub(crate) fn shared_volume(first: &Solid, second: &Solid) -> Result<f64, KernelError> {
    let exact = first.manifold().boolean_with_engine(second.manifold(), OpType::Intersect, BooleanEngine::Exact);
    if exact.status() == ManifoldStatus::NoError {
        return Ok(exact.volume());
    }
    Ok(intersect(first, second)?.volume())
}

fn has_phantom(result: &Manifold, first: &Solid, second: &Solid) -> bool {
    if result.is_empty() {
        return false;
    }
    let scale = scale_of(first.manifold()).max(scale_of(second.manifold()));
    let threshold = PHANTOM_RELATIVE_VOLUME * scale.powi(3);
    result.decompose().iter().any(|component| component.volume().abs() <= threshold)
}

fn scale_of(manifold: &Manifold) -> f64 {
    if manifold.is_empty() {
        return 0.0;
    }
    let bounds = manifold.bounding_box();
    let size = bounds.max - bounds.min;
    size.x.max(size.y).max(size.z)
}

fn merged_labels(solids: &[Solid]) -> Arc<LabelTable> {
    match solids {
        [] => Arc::default(),
        [single] => single.labels().clone(),
        [first, rest @ ..] => {
            Arc::new(rest.iter().fold((**first.labels()).clone(), |table, solid| table.merged(solid.labels())))
        }
    }
}
