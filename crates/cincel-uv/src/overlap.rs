//! Whether a flattened chart's border crosses itself: a fold that no single flipped triangle shows
//! (a long strip curling back over its own start).

use crate::topology::LocalMesh;
use crate::vector::{Vec2, signed_area_2};
use std::collections::HashMap;

pub(crate) fn boundary_crosses_itself(local: &LocalMesh, uvs: &[Vec2]) -> bool {
    let edges = boundary_edges(local);
    for (index, &(a, b)) in edges.iter().enumerate() {
        for &(c, d) in &edges[index + 1..] {
            let shares_vertex = a == c || a == d || b == c || b == d;
            if !shares_vertex && segments_cross(uvs[a], uvs[b], uvs[c], uvs[d]) {
                return true;
            }
        }
    }
    false
}

fn boundary_edges(local: &LocalMesh) -> Vec<(usize, usize)> {
    let mut uses: HashMap<(usize, usize), u32> = HashMap::new();
    for triangle in &local.triangles {
        for corner in 0..3 {
            let (a, b) = (triangle[corner], triangle[(corner + 1) % 3]);
            *uses.entry((a.min(b), a.max(b))).or_insert(0) += 1;
        }
    }
    let mut edges: Vec<(usize, usize)> =
        uses.into_iter().filter(|(_, count)| *count == 1).map(|(edge, _)| edge).collect();
    edges.sort_unstable();
    edges
}

/// Proper crossing only: touching at an end or running along each other does not count.
fn segments_cross(a: Vec2, b: Vec2, c: Vec2, d: Vec2) -> bool {
    let (side_c, side_d) = (signed_area_2(a, b, c), signed_area_2(a, b, d));
    let (side_a, side_b) = (signed_area_2(c, d, a), signed_area_2(c, d, b));
    side_c * side_d < 0.0 && side_a * side_b < 0.0
}
