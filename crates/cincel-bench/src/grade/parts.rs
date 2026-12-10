//! Part-by-part grading: each reference part is paired with the answer part that overlaps it most
//! (best pairs first, each answer part used once), so a model scores well only with every part in
//! its place, not with one lump of the right outline.

use super::voxel::{Grid, occupancy};
use crate::mesh::TriMesh;

/// Inside voxels of a mesh as sorted indices: parts are small next to the grid.
fn inside_cells(mesh: &TriMesh, grid: &Grid) -> Vec<u32> {
    occupancy(mesh, grid).into_iter().enumerate().filter(|&(_, inside)| inside).map(|(cell, _)| cell as u32).collect()
}

fn iou(first: &[u32], second: &[u32]) -> f64 {
    let (mut i, mut j, mut both) = (0, 0, 0usize);
    while i < first.len() && j < second.len() {
        match first[i].cmp(&second[j]) {
            std::cmp::Ordering::Less => i += 1,
            std::cmp::Ordering::Greater => j += 1,
            std::cmp::Ordering::Equal => {
                both += 1;
                i += 1;
                j += 1;
            }
        }
    }
    let either = first.len() + second.len() - both;
    if either == 0 { 0.0 } else { both as f64 / either as f64 }
}

pub fn match_parts(reference: &[(String, TriMesh)], answer: &[(String, TriMesh)], grid: &Grid) -> serde_json::Value {
    let expected: Vec<Vec<u32>> = reference.iter().map(|(_, mesh)| inside_cells(mesh, grid)).collect();
    let given: Vec<Vec<u32>> = answer.iter().map(|(_, mesh)| inside_cells(mesh, grid)).collect();
    let mut pairs: Vec<(f64, usize, usize)> = (0..expected.len())
        .flat_map(|r| (0..given.len()).map(move |a| (r, a)))
        .map(|(r, a)| (iou(&expected[r], &given[a]), r, a))
        .collect();
    pairs.sort_by(|x, y| y.0.total_cmp(&x.0));
    let mut partner: Vec<Option<(usize, f64)>> = vec![None; expected.len()];
    let mut is_taken = vec![false; given.len()];
    for (score, r, a) in pairs {
        if score > 0.0 && partner[r].is_none() && !is_taken[a] {
            partner[r] = Some((a, score));
            is_taken[a] = true;
        }
    }
    let matches: Vec<serde_json::Value> = reference
        .iter()
        .zip(&partner)
        .map(|((name, _), pair)| match pair {
            Some((a, score)) => serde_json::json!({ "reference": name, "answer": answer[*a].0, "iou": score }),
            None => serde_json::json!({ "reference": name, "answer": null, "iou": 0.0 }),
        })
        .collect();
    let scores: Vec<f64> = partner.iter().map(|pair| pair.map_or(0.0, |(_, score)| score)).collect();
    serde_json::json!({
        "reference_count": reference.len(),
        "answer_count": answer.len(),
        // Unpaired reference parts count as 0.
        "mean_iou": scores.iter().sum::<f64>() / scores.len().max(1) as f64,
        "min_iou": scores.iter().copied().fold(f64::INFINITY, f64::min).min(1.0),
        "matches": matches,
    })
}
