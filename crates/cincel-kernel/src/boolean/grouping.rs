//! Splits operands into clusters whose bounding boxes touch or overlap. Different clusters cannot
//! share material, so they can be composed without a boolean.

use crate::solid::Solid;

/// Boxes closer than this fraction of the larger box are treated as touching, so solids that only
/// meet at a face still go through a real union instead of an invalid compose.
const TOUCH_MARGIN_RELATIVE: f64 = 1e-9;

pub(crate) fn overlap_clusters(solids: &[Solid]) -> Vec<Vec<usize>> {
    let bounds: Vec<Option<([f64; 3], [f64; 3])>> = solids.iter().map(Solid::bounds).collect();
    let mut parent: Vec<usize> = (0..solids.len()).collect();
    for first in 0..solids.len() {
        for second in first + 1..solids.len() {
            if let (Some(a), Some(b)) = (bounds[first], bounds[second])
                && boxes_touch(a, b)
            {
                union(&mut parent, first, second);
            }
        }
    }
    let mut clusters: Vec<Vec<usize>> = Vec::new();
    let mut cluster_of_root = std::collections::HashMap::new();
    for index in 0..solids.len() {
        let root = find(&mut parent, index);
        let cluster = *cluster_of_root.entry(root).or_insert_with(|| {
            clusters.push(Vec::new());
            clusters.len() - 1
        });
        clusters[cluster].push(index);
    }
    clusters
}

fn boxes_touch(a: ([f64; 3], [f64; 3]), b: ([f64; 3], [f64; 3])) -> bool {
    (0..3).all(|axis| {
        let margin = TOUCH_MARGIN_RELATIVE * (a.1[axis] - a.0[axis]).max(b.1[axis] - b.0[axis]).max(1.0);
        a.0[axis] <= b.1[axis] + margin && b.0[axis] <= a.1[axis] + margin
    })
}

fn find(parent: &mut [usize], index: usize) -> usize {
    let mut root = index;
    while parent[root] != root {
        root = parent[root];
    }
    let mut current = index;
    while parent[current] != root {
        let next = parent[current];
        parent[current] = root;
        current = next;
    }
    root
}

fn union(parent: &mut [usize], first: usize, second: usize) {
    let (root_first, root_second) = (find(parent, first), find(parent, second));
    parent[root_first.max(root_second)] = root_first.min(root_second);
}
