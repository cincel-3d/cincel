//! Attribute-aware edge-collapse simplification for levels of detail: a pure-Rust port of
//! meshoptimizer 1.3's `meshopt_simplifyWithAttributes` (MIT, see NOTICE-meshoptimizer), with no
//! options set. Pure Rust keeps the result bit-identical on every platform and in WebAssembly,
//! which a C++ build compiled by different compilers cannot promise.

mod adjacency;
mod classify;
mod collapse;
mod fill;
mod perform;
mod quadric;
mod weld;

use adjacency::Adjacency;
use collapse::Surface;
use fill::Quadrics;
use perform::Goals;
use quadric::{Quadric, QuadricGrad, Vector3};

/// The kept triangles (indices into the input vertices) and their error, as a share of the mesh's
/// largest bounding-box side.
#[derive(Debug, Clone, PartialEq)]
pub struct Simplified {
    pub indices: Vec<u32>,
    pub error: f32,
}

/// Collapses edges, cheapest first, until `target_index_count` indices remain or the next
/// collapse would err by more than `target_error` (a share of the mesh size). Vertices that share
/// a position but differ in attributes (seams) only move along their seam; open borders stay put.
/// `attributes` holds `weights.len()` values per vertex, each scaled by its weight.
pub fn simplify(
    indices: &[u32],
    positions: &[[f32; 3]],
    attributes: &[f32],
    weights: &[f32],
    target_index_count: usize,
    target_error: f32,
) -> Simplified {
    validate(indices, positions, attributes, weights, target_index_count, target_error);
    let mut result = indices.to_vec();
    let mut adjacency = Adjacency::new(positions.len(), indices.len());
    adjacency.update(&result, None);
    let weld = weld::weld(positions);
    let (kinds, mut loops) = classify::classify(&adjacency, &weld);
    let scaled = rescale(positions);
    let (attribute_values, attribute_count) = weighted_attributes(attributes, weights, positions.len());
    let mut quadrics = Quadrics {
        position: vec![Quadric::default(); positions.len()],
        attribute: vec![Quadric::default(); if attribute_count > 0 { positions.len() } else { 0 }],
        gradients: vec![QuadricGrad::default(); positions.len() * attribute_count],
        attribute_count,
    };
    fill::face_quadrics(&mut quadrics.position, &result, &scaled, &weld.remap);
    fill::vertex_quadrics(&mut quadrics.position, &scaled, &weld.remap);
    fill::edge_quadrics(&mut quadrics.position, &result, &scaled, &weld.remap, &kinds, &loops);
    if attribute_count > 0 {
        fill::attribute_quadrics(&mut quadrics, &result, &scaled, &attribute_values);
    }
    let capacity = collapse::bound(&adjacency, &kinds, indices.len());
    let surface = Surface { positions: &scaled, attributes: &attribute_values, weld: &weld, kinds: &kinds };
    // Errors are compared squared, as quadrics measure them.
    let error_limit = target_error * target_error;
    let mut result_error = 0.0f32;
    while result.len() > target_index_count {
        // From here on adjacency follows the welded topology of the result so far.
        adjacency.update(&result, Some(&weld.remap));
        let mut collapses = collapse::pick(capacity, &result, &weld, &kinds, &loops);
        if collapses.is_empty() {
            break;
        }
        collapse::rank(&mut collapses, &surface, &quadrics, &loops);
        let order = collapse::sort(&collapses);
        let goals = Goals { triangles: (result.len() - target_index_count) / 3, error_limit };
        let pass = perform::perform(&collapses, &order, &surface, &loops, &adjacency, &goals, &mut result_error);
        if pass.collapses == 0 {
            break;
        }
        perform::merge_quadrics(&mut quadrics, &pass.remap, &weld.remap);
        perform::remap_loop(&mut loops.forward, &pass.remap);
        perform::remap_loop(&mut loops.backward, &pass.remap);
        perform::remap_indices(&mut result, &pass.remap, &weld.remap);
    }
    Simplified { indices: result, error: result_error.sqrt() }
}

fn validate(
    indices: &[u32],
    positions: &[[f32; 3]],
    attributes: &[f32],
    weights: &[f32],
    target_index_count: usize,
    target_error: f32,
) {
    assert!(indices.len().is_multiple_of(3), "simplify: {} indices are not whole triangles", indices.len());
    assert!(
        target_index_count <= indices.len(),
        "simplify: target of {target_index_count} indices exceeds the {} given",
        indices.len()
    );
    assert!(target_error >= 0.0, "simplify: target error {target_error} is negative");
    if let Some(&index) = indices.iter().find(|&&index| index as usize >= positions.len()) {
        panic!("simplify: index {index} is past the {} vertices", positions.len());
    }
    assert!(
        weights.iter().all(|&weight| weight >= 0.0),
        "simplify: attribute weights {weights:?} include a negative one"
    );
    assert_eq!(
        attributes.len(),
        positions.len() * weights.len(),
        "simplify: {} attribute values for {} vertices of {} attributes",
        attributes.len(),
        positions.len(),
        weights.len()
    );
}

/// Positions moved to the bounding box's corner and divided by its largest side, so errors are
/// shares of the mesh size.
fn rescale(positions: &[[f32; 3]]) -> Vec<Vector3> {
    let mut low = [f32::MAX; 3];
    let mut high = [-f32::MAX; 3];
    for position in positions {
        for axis in 0..3 {
            let value = position[axis];
            low[axis] = if low[axis] > value { value } else { low[axis] };
            high[axis] = if high[axis] < value { value } else { high[axis] };
        }
    }
    let mut extent = 0.0f32;
    for axis in 0..3 {
        let side = high[axis] - low[axis];
        extent = if side < extent { extent } else { side };
    }
    let scale = if extent == 0.0 { 0.0 } else { 1.0 / extent };
    positions
        .iter()
        .map(|p| Vector3 { x: (p[0] - low[0]) * scale, y: (p[1] - low[1]) * scale, z: (p[2] - low[2]) * scale })
        .collect()
}

/// Attribute values times their weights, keeping only attributes of nonzero weight.
fn weighted_attributes(attributes: &[f32], weights: &[f32], vertex_count: usize) -> (Vec<f32>, usize) {
    let used: Vec<usize> = (0..weights.len()).filter(|&attribute| weights[attribute] > 0.0).collect();
    let mut values = Vec::with_capacity(vertex_count * used.len());
    for vertex in 0..vertex_count {
        values
            .extend(used.iter().map(|&attribute| attributes[vertex * weights.len() + attribute] * weights[attribute]));
    }
    (values, used.len())
}
