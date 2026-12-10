//! Numbers that say how close two silhouettes are: overlap (IoU), how much of each contour lies
//! within a tolerance of the other (boundary F-score), and contour distances. IoU alone hides
//! errors on thin parts; the contour numbers expose them.

use crate::distance::distance_to;
use crate::mask::Mask;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SilhouetteMetrics {
    pub iou: f64,
    /// Share of both contours within the tolerance of the other contour.
    pub contour_score: f64,
    /// Mean and 95th-percentile contour distance, in pixels.
    pub mean_distance: f64,
    pub worst_distance: f64,
}

/// Contour distances above this percentile are outliers (a stray pixel), not the error to report.
const WORST_PERCENTILE: f64 = 0.95;

/// Distance from every pixel to each silhouette's contour, shared by the metrics and the zones.
pub struct EdgeDistances {
    pub reference_edge: Mask,
    pub model_edge: Mask,
    pub to_reference: Vec<f64>,
    pub to_model: Vec<f64>,
}

impl EdgeDistances {
    pub fn new(reference: &Mask, model: &Mask) -> Self {
        let (reference_edge, model_edge) = (reference.boundary(), model.boundary());
        let (to_reference, to_model) = (distance_to(&reference_edge), distance_to(&model_edge));
        Self { reference_edge, model_edge, to_reference, to_model }
    }
}

pub fn compare(reference: &Mask, model: &Mask, edges: &EdgeDistances, tolerance_px: f64) -> SilhouetteMetrics {
    let intersection = reference.combine(model, |a, b| a && b).count();
    let union = reference.combine(model, |a, b| a || b).count();
    let mut distances: Vec<f64> = edge_distances(&edges.model_edge, &edges.to_reference);
    let precision = share_within(&distances, tolerance_px);
    let reference_distances = edge_distances(&edges.reference_edge, &edges.to_model);
    let recall = share_within(&reference_distances, tolerance_px);
    distances.extend(reference_distances);
    distances.retain(|distance| distance.is_finite());
    distances.sort_by(f64::total_cmp);
    let contour_score = if precision + recall > 0.0 { 2.0 * precision * recall / (precision + recall) } else { 0.0 };
    SilhouetteMetrics {
        iou: if union == 0 { 1.0 } else { intersection as f64 / union as f64 },
        contour_score,
        mean_distance: if distances.is_empty() { 0.0 } else { distances.iter().sum::<f64>() / distances.len() as f64 },
        worst_distance: distances
            .get(((distances.len() as f64 * WORST_PERCENTILE) as usize).min(distances.len().saturating_sub(1)))
            .copied()
            .unwrap_or(0.0),
    }
}

fn edge_distances(edge: &Mask, distances: &[f64]) -> Vec<f64> {
    edge.pixels().iter().zip(distances).filter(|(on_edge, _)| **on_edge).map(|(_, distance)| *distance).collect()
}

fn share_within(distances: &[f64], tolerance: f64) -> f64 {
    if distances.is_empty() {
        return 0.0;
    }
    distances.iter().filter(|distance| **distance <= tolerance).count() as f64 / distances.len() as f64
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn identical_shapes_score_perfectly() {
        let square = Mask::from_fn(50, 50, |c, r| (10..40).contains(&c) && (10..40).contains(&r));
        let metrics = compare(&square, &square, &EdgeDistances::new(&square, &square), 1.0);
        assert_eq!((metrics.iou, metrics.contour_score, metrics.worst_distance), (1.0, 1.0, 0.0));
    }

    #[test]
    fn a_missing_thin_spike_hurts_the_contour_more_than_the_overlap() {
        let body = |c: usize, r: usize| (10..90).contains(&c) && (40..90).contains(&r);
        let reference = Mask::from_fn(100, 100, |c, r| body(c, r) || ((48..52).contains(&c) && (5..40).contains(&r)));
        let model = Mask::from_fn(100, 100, body);
        let metrics = compare(&reference, &model, &EdgeDistances::new(&reference, &model), 1.5);
        assert!(metrics.iou > 0.95, "{metrics:?}");
        assert!(metrics.contour_score < 0.9, "{metrics:?}");
        assert!(metrics.worst_distance > 20.0, "{metrics:?}");
    }
}
