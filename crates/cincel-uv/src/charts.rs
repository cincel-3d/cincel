//! Cuts a part's surface into charts that lie flat with little stretch. Each face group starts as
//! its own chart (a cube's sides, a cylinder's wall), cut again at sharp creases; a chart that is not a disk, or that stretches
//! too much once flattened, is split in two by its normals (or, if it is flat, by position) and
//! each half tried again. Seams therefore fall on the edges a modeler would pick first.

use crate::conformal::conformal;
use crate::cut::cut_worst_cone;
use crate::distortion::{Distortion, measure};
use crate::overlap::boundary_crosses_itself;
use crate::rigid::as_rigid_as_possible;
use crate::topology::LocalMesh;
use crate::vector::{Vec2, Vec3, cross, dot, length, normalized, sub};
use cincel_scene::TriangleMesh;
use std::collections::HashMap;

/// A flattened chart is kept when its area-weighted stretch stays under this…
const MAX_MEAN_STRETCH: f64 = 1.08;
/// …and no single triangle stretches past this.
const MAX_WORST_STRETCH: f64 = 1.6;
/// A conformal map stretching more than this many times the allowed amount is past what
/// rigid refinement can fix: the chart is split without trying.
const HOPELESS_FACTOR: f64 = 1.5;
/// Rounds of as-rigid-as-possible refinement after the conformal start.
const RIGID_ITERATIONS: usize = 6;
/// Seams tried from cone vertices before a chart is split in two instead.
const MAX_SEAMS: usize = 3;
/// Rounds of two-way clustering by normal before a split is cut.
const CLUSTER_ROUNDS: usize = 6;
/// Normals closer than this (as 1 − cos) count as one direction: the chart is flat.
const FLAT_TOLERANCE: f64 = 1e-6;
/// Neighbouring triangles whose normals differ by more than this (cosine of 40°) are on two sides
/// of a crease and start in different charts: unrolled across it, a box's walls become one long
/// strip that no square atlas holds well.
const CREASE_COSINE: f64 = 0.766;

#[derive(Clone)]
pub(crate) struct Chart {
    pub triangles: Vec<usize>,
    /// Texture coordinates of each triangle's three corners, in model units.
    pub corners: Vec<[Vec2; 3]>,
    pub distortion: Distortion,
}

/// Charts for every triangle of the mesh, grouped first by `triangle_faces`.
pub(crate) fn make_charts(mesh: &TriangleMesh) -> Vec<Chart> {
    let mut by_face: HashMap<u32, Vec<usize>> = HashMap::new();
    for triangle in 0..mesh.triangles.len() {
        by_face.entry(mesh.triangle_faces.get(triangle).copied().unwrap_or(0)).or_default().push(triangle);
    }
    let mut groups: Vec<(u32, Vec<usize>)> = by_face.into_iter().collect();
    groups.sort_by_key(|(face, _)| *face);
    charts_of(mesh, groups.into_iter().flat_map(|(_, group)| connected_parts(mesh, &group)).collect())
}

/// Flattens each piece, splitting the ones that will not lie flat until all do.
fn charts_of(mesh: &TriangleMesh, mut pending: Vec<Vec<usize>>) -> Vec<Chart> {
    let mut charts = Vec::new();
    while let Some(triangles) = pending.pop() {
        match flatten(mesh, &triangles) {
            Some(chart) => charts.push(chart),
            None => pending.extend(halves(mesh, &triangles)),
        }
    }
    charts.sort_by_key(|chart| chart.triangles[0]);
    charts
}

/// The chart cut in two and flattened again, for when its shape wastes atlas space.
pub(crate) fn split_chart(mesh: &TriangleMesh, chart: &Chart) -> Vec<Chart> {
    charts_of(mesh, halves(mesh, &chart.triangles))
}

fn halves(mesh: &TriangleMesh, triangles: &[usize]) -> Vec<Vec<usize>> {
    split(mesh, triangles).into_iter().flat_map(|half| connected_parts(mesh, &half)).collect()
}

/// The chart laid flat, opened along seams from its cone vertices if needed, or `None` when it
/// must be split instead.
fn flatten(mesh: &TriangleMesh, triangles: &[usize]) -> Option<Chart> {
    let mut local = LocalMesh::of(mesh, triangles);
    // A flat face lies on its own plane exactly, holes and all, so it never needs cutting.
    let is_flat = is_flat(mesh, triangles);
    let is_single = triangles.len() == 1;
    if !is_single && !is_flat && !local.is_disk() {
        return None;
    }
    for _ in 0..MAX_SEAMS {
        if let Some(chart) = try_flatten(&local, triangles, is_flat, is_single) {
            return Some(chart);
        }
        local = cut_worst_cone(&local)?;
    }
    try_flatten(&local, triangles, is_flat, is_single)
}

/// Conformal map first; the slower rigid refinement only when that is close but not good enough.
fn try_flatten(local: &LocalMesh, triangles: &[usize], is_flat: bool, is_single: bool) -> Option<Chart> {
    let positions: Vec<[Vec3; 3]> = local.triangles.iter().map(|t| t.map(|vertex| local.positions[vertex])).collect();
    let mut uvs = conformal(local);
    let mut distortion = measure(&positions, &corners_of(local, &uvs));
    if !is_flat && !is_single && !is_good(&distortion) {
        if distortion.mean_stretch > MAX_MEAN_STRETCH * HOPELESS_FACTOR {
            return None;
        }
        as_rigid_as_possible(local, &mut uvs, RIGID_ITERATIONS);
        distortion = measure(&positions, &corners_of(local, &uvs));
    }
    let is_clean = !distortion.has_flips && !boundary_crosses_itself(local, &uvs);
    let corners = corners_of(local, &uvs);
    (is_single || (is_good(&distortion) && is_clean)).then(|| Chart {
        triangles: triangles.to_vec(),
        corners,
        distortion,
    })
}

fn is_good(distortion: &Distortion) -> bool {
    distortion.mean_stretch <= MAX_MEAN_STRETCH
        && distortion.worst_stretch <= MAX_WORST_STRETCH
        && !distortion.has_flips
}

fn corners_of(local: &LocalMesh, uvs: &[Vec2]) -> Vec<[Vec2; 3]> {
    local.triangles.iter().map(|triangle| triangle.map(|vertex| uvs[vertex])).collect()
}

/// Two halves by normal direction, or by position along the chart's longest side when the
/// normals do not separate.
fn split(mesh: &TriangleMesh, triangles: &[usize]) -> [Vec<usize>; 2] {
    let normals: Vec<(Vec3, f64)> = triangles.iter().map(|&triangle| normal_and_area(mesh, triangle)).collect();
    let mean = normalized(normals.iter().fold([0.0; 3], |sum, (normal, area)| add_scaled(sum, *normal, *area)));
    let first = farthest(&normals, mean);
    let mut seeds = [first, farthest(&normals, first)];
    let mut sides = vec![false; triangles.len()];
    for _ in 0..CLUSTER_ROUNDS {
        for (side, (normal, _)) in sides.iter_mut().zip(&normals) {
            *side = dot(*normal, seeds[1]) > dot(*normal, seeds[0]);
        }
        seeds = [false, true].map(|wanted| {
            let sum = normals
                .iter()
                .zip(&sides)
                .filter(|(_, side)| **side == wanted)
                .fold([0.0; 3], |sum, ((normal, area), _)| add_scaled(sum, *normal, *area));
            normalized(sum)
        });
    }
    let halves = partition(triangles, &sides);
    if halves.iter().any(Vec::is_empty) { split_by_position(mesh, triangles) } else { halves }
}

fn split_by_position(mesh: &TriangleMesh, triangles: &[usize]) -> [Vec<usize>; 2] {
    let centroids: Vec<Vec3> = triangles.iter().map(|&triangle| centroid(mesh, triangle)).collect();
    let axis = (0..3).max_by(|a, b| spread(&centroids, *a).total_cmp(&spread(&centroids, *b))).unwrap_or(0);
    let mut order: Vec<f64> = centroids.iter().map(|point| point[axis]).collect();
    order.sort_by(f64::total_cmp);
    let median = order[order.len() / 2];
    let sides: Vec<bool> = centroids.iter().map(|point| point[axis] >= median).collect();
    let halves = partition(triangles, &sides);
    if halves.iter().any(Vec::is_empty) {
        let middle = triangles.len() / 2;
        return [triangles[..middle].to_vec(), triangles[middle..].to_vec()];
    }
    halves
}

fn partition(triangles: &[usize], sides: &[bool]) -> [Vec<usize>; 2] {
    let mut halves = [Vec::new(), Vec::new()];
    for (triangle, side) in triangles.iter().zip(sides) {
        halves[usize::from(*side)].push(*triangle);
    }
    halves
}

/// Splits triangles into pieces connected through shared edges that are not creases.
fn connected_parts(mesh: &TriangleMesh, triangles: &[usize]) -> Vec<Vec<usize>> {
    let mut by_edge: HashMap<(u32, u32), Vec<usize>> = HashMap::new();
    for (index, &triangle) in triangles.iter().enumerate() {
        let corners = mesh.triangles[triangle];
        for corner in 0..3 {
            let (a, b) = (corners[corner], corners[(corner + 1) % 3]);
            by_edge.entry((a.min(b), a.max(b))).or_default().push(index);
        }
    }
    let normals: Vec<Vec3> = triangles.iter().map(|&triangle| normal_and_area(mesh, triangle).0).collect();
    let mut neighbours = vec![Vec::new(); triangles.len()];
    for sharing in by_edge.values() {
        for &a in sharing {
            let smooth = |b: &usize| *b != a && dot(normals[a], normals[*b]) >= CREASE_COSINE;
            neighbours[a].extend(sharing.iter().copied().filter(smooth));
        }
    }
    let mut part_of = vec![usize::MAX; triangles.len()];
    let mut parts = Vec::new();
    for start in 0..triangles.len() {
        if part_of[start] != usize::MAX {
            continue;
        }
        let mut part = Vec::new();
        let mut stack = vec![start];
        part_of[start] = parts.len();
        while let Some(index) = stack.pop() {
            part.push(triangles[index]);
            for &next in &neighbours[index] {
                if part_of[next] == usize::MAX {
                    part_of[next] = parts.len();
                    stack.push(next);
                }
            }
        }
        part.sort_unstable();
        parts.push(part);
    }
    parts
}

fn is_flat(mesh: &TriangleMesh, triangles: &[usize]) -> bool {
    let first = normal_and_area(mesh, triangles[0]).0;
    triangles.iter().all(|&triangle| 1.0 - dot(normal_and_area(mesh, triangle).0, first) < FLAT_TOLERANCE)
}

fn normal_and_area(mesh: &TriangleMesh, triangle: usize) -> (Vec3, f64) {
    let [a, b, c] = mesh.triangles[triangle].map(|vertex| mesh.positions[vertex as usize]);
    let doubled = cross(sub(b, a), sub(c, a));
    (normalized(doubled), length(doubled) / 2.0)
}

fn centroid(mesh: &TriangleMesh, triangle: usize) -> Vec3 {
    let [a, b, c] = mesh.triangles[triangle].map(|vertex| mesh.positions[vertex as usize]);
    [0, 1, 2].map(|axis| (a[axis] + b[axis] + c[axis]) / 3.0)
}

fn farthest(normals: &[(Vec3, f64)], from: Vec3) -> Vec3 {
    normals.iter().map(|(normal, _)| *normal).min_by(|a, b| dot(*a, from).total_cmp(&dot(*b, from))).unwrap_or(from)
}

fn spread(points: &[Vec3], axis: usize) -> f64 {
    let (low, high) = points.iter().fold((f64::MAX, f64::MIN), |(low, high), p| (low.min(p[axis]), high.max(p[axis])));
    high - low
}

fn add_scaled(sum: Vec3, value: Vec3, scale: f64) -> Vec3 {
    [sum[0] + value[0] * scale, sum[1] + value[1] * scale, sum[2] + value[2] * scale]
}
