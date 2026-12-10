//! UV unwrapping for game export, written for Cincel: cuts each part into charts along its face
//! groups, flattens them (least squares conformal maps refined as-rigid-as-possible), and packs
//! them into one square atlas at a common texel density. No dependencies beyond the scene types.

mod charts;
mod cholesky;
mod conformal;
mod cut;
mod distortion;
mod layout;
mod least_squares;
mod orient;
mod overlap;
mod packing;
mod raster;
mod rigid;
mod topology;
mod vector;

use cincel_scene::TriangleMesh;

#[derive(Debug, Clone, Copy)]
pub struct UnwrapOptions {
    /// Side of the texture the atlas is meant for, in pixels.
    pub resolution: u32,
    /// Free pixels kept between charts so mipmaps and filtering do not bleed one into another.
    pub padding_pixels: u32,
}

impl Default for UnwrapOptions {
    fn default() -> Self {
        Self { resolution: 1024, padding_pixels: 4 }
    }
}

#[derive(Debug, Clone, Default)]
pub struct Unwrap {
    /// Texture coordinates of each triangle's corners, 0..1 with v pointing up.
    pub corner_uvs: Vec<[[f32; 2]; 3]>,
    /// Chart of each triangle: vertices must split where neighbouring triangles' charts differ.
    pub triangle_charts: Vec<u32>,
    pub chart_count: usize,
    /// Area-weighted stretch over all charts; 1 means none.
    pub mean_stretch: f64,
    pub worst_stretch: f64,
    /// Share of the atlas covered by charts.
    pub fill: f64,
}

pub fn unwrap(mesh: &TriangleMesh, options: UnwrapOptions) -> Unwrap {
    if mesh.triangles.is_empty() {
        return Unwrap::default();
    }
    let area = surface_area(mesh, &(0..mesh.triangles.len()).collect::<Vec<_>>());
    let layout = layout::best_layout(mesh, charts::make_charts(mesh), area, options);
    let mut result = Unwrap {
        corner_uvs: vec![[[0.0; 2]; 3]; mesh.triangles.len()],
        triangle_charts: vec![0; mesh.triangles.len()],
        chart_count: layout.charts.len(),
        fill: layout.fill,
        ..Default::default()
    };
    let (mut weighted, mut total) = (0.0, 0.0);
    let pieces = layout.charts.iter().zip(&layout.oriented).zip(&layout.placements);
    for (index, ((chart, shape), placement)) in pieces.enumerate() {
        let chart_area = surface_area(mesh, &chart.triangles);
        weighted += chart.distortion.mean_stretch * chart_area;
        total += chart_area;
        result.worst_stretch = result.worst_stretch.max(chart.distortion.worst_stretch);
        for (&triangle, corners) in chart.triangles.iter().zip(&shape.corners) {
            result.triangle_charts[triangle] = index as u32;
            result.corner_uvs[triangle] = corners.map(|point| {
                let [x, y] = packing::turned_point(point, shape.size, placement.quarter_turns);
                [((x + placement.offset[0]) / layout.side) as f32, ((y + placement.offset[1]) / layout.side) as f32]
            });
        }
    }
    result.mean_stretch = weighted / total.max(f64::MIN_POSITIVE);
    result
}

fn surface_area(mesh: &TriangleMesh, triangles: &[usize]) -> f64 {
    triangles
        .iter()
        .map(|&triangle| {
            let [a, b, c] = mesh.triangles[triangle].map(|vertex| mesh.positions[vertex as usize]);
            vector::length(vector::cross(vector::sub(b, a), vector::sub(c, a))) / 2.0
        })
        .sum()
}
