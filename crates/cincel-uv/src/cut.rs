//! Opens a chart along a seam so it can lie flat. A vertex whose corner angles add up to far less
//! (a cone's tip) or more (a saddle) than a full turn cannot be flattened without stretch while it
//! is inside the chart; cutting the shortest path from it to the border turns it into a border
//! vertex, the way a paper cone is slit to unroll it.

use crate::topology::LocalMesh;
use crate::vector::{dot, length, normalized, sub};
use std::cmp::Reverse;
use std::collections::{BinaryHeap, HashMap, HashSet};

/// Angle deficit (radians) from which an interior vertex is a cone worth a seam.
const CONE_DEFICIT: f64 = 0.35;

/// The chart with a seam from its worst cone vertex to the border, or `None` if it has none.
pub(crate) fn cut_worst_cone(local: &LocalMesh) -> Option<LocalMesh> {
    let boundary: HashSet<usize> = local.boundary_vertices().into_iter().collect();
    if boundary.is_empty() {
        return None;
    }
    let sums = angle_sums(local);
    let cone = (0..local.positions.len())
        .filter(|vertex| !boundary.contains(vertex))
        .map(|vertex| (vertex, (std::f64::consts::TAU - sums[vertex]).abs()))
        .filter(|(_, deficit)| *deficit > CONE_DEFICIT)
        .max_by(|a, b| a.1.total_cmp(&b.1))?
        .0;
    let path = shortest_path_to(local, cone, &boundary)?;
    let seam: HashSet<(usize, usize)> =
        path.windows(2).map(|pair| (pair[0].min(pair[1]), pair[0].max(pair[1]))).collect();
    Some(split_along(local, &seam))
}

fn angle_sums(local: &LocalMesh) -> Vec<f64> {
    let mut sums = vec![0.0; local.positions.len()];
    for triangle in &local.triangles {
        for corner in 0..3 {
            let at = local.positions[triangle[corner]];
            let to_next = normalized(sub(local.positions[triangle[(corner + 1) % 3]], at));
            let to_last = normalized(sub(local.positions[triangle[(corner + 2) % 3]], at));
            sums[triangle[corner]] += dot(to_next, to_last).clamp(-1.0, 1.0).acos();
        }
    }
    sums
}

/// Dijkstra over edge lengths from `start` to the nearest vertex in `targets`.
fn shortest_path_to(local: &LocalMesh, start: usize, targets: &HashSet<usize>) -> Option<Vec<usize>> {
    let mut neighbours: HashMap<usize, Vec<usize>> = HashMap::new();
    for triangle in &local.triangles {
        for corner in 0..3 {
            neighbours.entry(triangle[corner]).or_default().push(triangle[(corner + 1) % 3]);
            neighbours.entry(triangle[(corner + 1) % 3]).or_default().push(triangle[corner]);
        }
    }
    let mut distance = vec![f64::MAX; local.positions.len()];
    let mut previous = vec![usize::MAX; local.positions.len()];
    let mut queue = BinaryHeap::new();
    distance[start] = 0.0;
    queue.push(Reverse((Ordered(0.0), start)));
    while let Some(Reverse((Ordered(reached), vertex))) = queue.pop() {
        if reached > distance[vertex] {
            continue;
        }
        if targets.contains(&vertex) {
            let mut path = vec![vertex];
            while let Some(&last) = path.last().filter(|last| **last != start) {
                path.push(previous[last]);
            }
            return Some(path);
        }
        for &next in neighbours.get(&vertex).into_iter().flatten() {
            let candidate = reached + length(sub(local.positions[next], local.positions[vertex]));
            if candidate < distance[next] {
                distance[next] = candidate;
                previous[next] = vertex;
                queue.push(Reverse((Ordered(candidate), next)));
            }
        }
    }
    None
}

/// Gives each vertex one copy per fan of its triangles that stays connected without crossing a
/// seam edge.
fn split_along(local: &LocalMesh, seam: &HashSet<(usize, usize)>) -> LocalMesh {
    let corner_count = local.triangles.len() * 3;
    let mut parent: Vec<usize> = (0..corner_count).collect();
    let mut by_edge: HashMap<(usize, usize), Vec<usize>> = HashMap::new();
    for (index, triangle) in local.triangles.iter().enumerate() {
        for corner in 0..3 {
            let (a, b) = (triangle[corner], triangle[(corner + 1) % 3]);
            by_edge.entry((a.min(b), a.max(b))).or_default().push(index);
        }
    }
    let corner_of = |triangle: usize, vertex: usize| {
        triangle * 3 + local.triangles[triangle].iter().position(|v| *v == vertex).unwrap_or(0)
    };
    for (edge, sharing) in &by_edge {
        if seam.contains(edge) || sharing.len() != 2 {
            continue;
        }
        for vertex in [edge.0, edge.1] {
            union(&mut parent, corner_of(sharing[0], vertex), corner_of(sharing[1], vertex));
        }
    }
    let mut copy_of: HashMap<usize, usize> = HashMap::new();
    let mut result = LocalMesh { sources: Vec::new(), positions: Vec::new(), triangles: Vec::new() };
    for (index, triangle) in local.triangles.iter().enumerate() {
        let corners = std::array::from_fn(|corner| {
            let root = find(&mut parent, index * 3 + corner);
            *copy_of.entry(root).or_insert_with(|| {
                result.sources.push(local.sources[triangle[corner]]);
                result.positions.push(local.positions[triangle[corner]]);
                result.positions.len() - 1
            })
        });
        result.triangles.push(corners);
    }
    result
}

fn find(parent: &mut [usize], mut item: usize) -> usize {
    while parent[item] != item {
        parent[item] = parent[parent[item]];
        item = parent[item];
    }
    item
}

fn union(parent: &mut [usize], a: usize, b: usize) {
    let (root_a, root_b) = (find(parent, a), find(parent, b));
    parent[root_a.max(root_b)] = root_a.min(root_b);
}

/// f64 with a total order, for the priority queue.
struct Ordered(f64);
impl PartialEq for Ordered {
    fn eq(&self, other: &Self) -> bool {
        self.cmp(other).is_eq()
    }
}
impl Eq for Ordered {}
impl PartialOrd for Ordered {
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other))
    }
}
impl Ord for Ordered {
    fn cmp(&self, other: &Self) -> std::cmp::Ordering {
        self.0.total_cmp(&other.0)
    }
}
