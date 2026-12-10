//! Volume IoU on a voxel grid. Each connected piece is voxelized alone: a voxel is inside a piece
//! when at least two of three axis-aligned rays through its centre cross that piece an odd number
//! of times before it, which tolerates the small holes and flipped triangles of broken answers.
//! Pieces then add up, so parts that overlap stay solid (parity over the whole mesh would carve
//! the overlap out); a piece turned inside out within another one is a void and subtracts.

use crate::check::components;
use crate::mesh::TriMesh;

/// Rays are nudged off the voxel centres by these fractions of a voxel, different per axis, so
/// they never run exactly along the edges of grid-aligned models.
const RAY_NUDGE: [f64; 3] = [1.234e-6, 2.345e-6, 3.456e-6];
const VOTES_NEEDED: u8 = 2;

pub struct Grid {
    pub origin: [f64; 3],
    pub cell: f64,
    pub counts: [usize; 3],
}

impl Grid {
    /// Cubic voxels over `low..high`, `cells` across the longest side, one cell of margin.
    pub fn over(low: [f64; 3], high: [f64; 3], cells: usize) -> Self {
        let longest = (0..3).map(|axis| high[axis] - low[axis]).fold(0.0, f64::max).max(f64::MIN_POSITIVE);
        let cell = longest / cells as f64;
        let origin = low.map(|value| value - cell);
        let counts = std::array::from_fn(|axis| ((high[axis] - low[axis]) / cell).ceil() as usize + 2);
        Self { origin, cell, counts }
    }

    fn index(&self, voxel: [usize; 3]) -> usize {
        (voxel[2] * self.counts[1] + voxel[1]) * self.counts[0] + voxel[0]
    }

    fn len(&self) -> usize {
        self.counts.iter().product()
    }

    /// Cells whose centres can lie inside `mesh`: its bounds, clamped to the grid.
    fn cells_around(&self, mesh: &TriMesh) -> Option<[std::ops::Range<usize>; 3]> {
        let (low, high) = mesh.bounds()?;
        Some(std::array::from_fn(|axis| {
            let first = ((low[axis] - self.origin[axis]) / self.cell - 0.5).floor().max(0.0) as usize;
            let last = ((high[axis] - self.origin[axis]) / self.cell + 0.5).ceil() as usize;
            first.min(self.counts[axis])..last.min(self.counts[axis])
        }))
    }
}

/// Voxels inside one piece, by majority vote of the three ray directions.
fn piece_cells(piece: &TriMesh, grid: &Grid) -> Vec<usize> {
    let Some(cells) = grid.cells_around(piece) else { return Vec::new() };
    // Votes over the piece's own box only: pieces are often tiny next to the whole grid.
    let local = |voxel: [usize; 3]| {
        let [x, y, z] = std::array::from_fn(|axis| voxel[axis] - cells[axis].start);
        (z * cells[1].len() + y) * cells[0].len() + x
    };
    let mut votes = vec![0u8; cells.iter().map(|range| range.len()).product()];
    let mut voted = Vec::new();
    for axis in 0..3 {
        for voxel in inside_along(piece, grid, &cells, axis) {
            let slot = &mut votes[local(voxel)];
            *slot += 1;
            if *slot == VOTES_NEEDED {
                voted.push(grid.index(voxel));
            }
        }
    }
    voted
}

/// Inside flags for every voxel of `grid`.
pub fn occupancy(mesh: &TriMesh, grid: &Grid) -> Vec<bool> {
    let pieces = components(mesh);
    let signed_volume = |piece: &TriMesh| crate::check::inspect(piece).volume;
    let (inverted, upright): (Vec<&TriMesh>, Vec<&TriMesh>) =
        pieces.iter().partition(|piece| signed_volume(piece) < 0.0);
    let mut depth = vec![0i32; grid.len()];
    for piece in upright {
        piece_cells(piece, grid).into_iter().for_each(|cell| depth[cell] += 1);
    }
    for piece in inverted {
        let cells = piece_cells(piece, grid);
        // Mostly inside other material: a cavity. Otherwise a whole body exported inside out,
        // which still is that body.
        let enclosed = cells.iter().filter(|&&cell| depth[cell] > 0).count();
        let change = if 2 * enclosed >= cells.len() { -1 } else { 1 };
        cells.into_iter().for_each(|cell| depth[cell] += change);
    }
    depth.into_iter().map(|count| count > 0).collect()
}

/// For rays along `axis` within `cells`: every voxel with odd crossings before its centre.
fn inside_along(mesh: &TriMesh, grid: &Grid, cells: &[std::ops::Range<usize>; 3], axis: usize) -> Vec<[usize; 3]> {
    let (u, v) = ((axis + 1) % 3, (axis + 2) % 3);
    let ray_coordinate =
        |plane: usize, index: usize| grid.origin[plane] + (index as f64 + 0.5 + RAY_NUDGE[plane]) * grid.cell;
    let (width, height) = (cells[u].len(), cells[v].len());
    let mut crossings: Vec<Vec<f64>> = vec![Vec::new(); width * height];
    for triangle in 0..mesh.triangles.len() {
        let corners = mesh.corners(triangle);
        let span = |plane: usize| {
            let (low, high) = corners.iter().fold((f64::INFINITY, f64::NEG_INFINITY), |(low, high), point| {
                (low.min(point[plane]), high.max(point[plane]))
            });
            let first = ((low - grid.origin[plane]) / grid.cell - 0.5).ceil().max(0.0) as usize;
            let last = (((high - grid.origin[plane]) / grid.cell - 0.5).floor().max(-1.0) + 1.0) as usize;
            first.max(cells[plane].start)..last.min(cells[plane].end)
        };
        for i in span(u) {
            for j in span(v) {
                if let Some(depth) = ray_hit(corners, (u, v, axis), ray_coordinate(u, i), ray_coordinate(v, j)) {
                    crossings[(j - cells[v].start) * width + (i - cells[u].start)].push(depth);
                }
            }
        }
    }
    let mut inside = Vec::new();
    for j in cells[v].clone() {
        for i in cells[u].clone() {
            let line = &mut crossings[(j - cells[v].start) * width + (i - cells[u].start)];
            if line.is_empty() {
                continue;
            }
            line.sort_by(f64::total_cmp);
            for k in cells[axis].clone() {
                let centre = grid.origin[axis] + (k as f64 + 0.5) * grid.cell;
                if line.partition_point(|&depth| depth < centre) % 2 == 1 {
                    let mut voxel = [0; 3];
                    (voxel[u], voxel[v], voxel[axis]) = (i, j, k);
                    inside.push(voxel);
                }
            }
        }
    }
    inside
}

/// Where the ray at (a, b) in the (u, v) plane crosses the triangle, as a coordinate along `axis`.
fn ray_hit(corners: [[f64; 3]; 3], (u, v, axis): (usize, usize, usize), a: f64, b: f64) -> Option<f64> {
    let [p, q, r] = corners;
    let area = (q[u] - p[u]) * (r[v] - p[v]) - (r[u] - p[u]) * (q[v] - p[v]);
    if area.abs() < f64::MIN_POSITIVE {
        return None;
    }
    let weight_q = ((a - p[u]) * (r[v] - p[v]) - (r[u] - p[u]) * (b - p[v])) / area;
    let weight_r = ((q[u] - p[u]) * (b - p[v]) - (a - p[u]) * (q[v] - p[v])) / area;
    let weight_p = 1.0 - weight_q - weight_r;
    (weight_p >= 0.0 && weight_q >= 0.0 && weight_r >= 0.0)
        .then(|| weight_p * p[axis] + weight_q * q[axis] + weight_r * r[axis])
}

/// Intersection over union of two meshes' volumes on one grid.
pub fn iou(first: &TriMesh, second: &TriMesh, grid: &Grid) -> f64 {
    let (a, b) = (occupancy(first, grid), occupancy(second, grid));
    let both = a.iter().zip(&b).filter(|(x, y)| **x && **y).count();
    let either = a.iter().zip(&b).filter(|(x, y)| **x || **y).count();
    if either == 0 { 0.0 } else { both as f64 / either as f64 }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Closed cube from `low` to `high`, outward-facing unless `inverted`.
    fn cube(low: [f64; 3], high: [f64; 3], inverted: bool) -> TriMesh {
        let positions = (0..8)
            .map(|corner| [0, 1, 2].map(|axis| if corner >> axis & 1 == 1 { high[axis] } else { low[axis] }))
            .collect();
        let quads = [[0, 2, 3, 1], [4, 5, 7, 6], [0, 1, 5, 4], [2, 6, 7, 3], [0, 4, 6, 2], [1, 3, 7, 5]];
        let triangles = quads
            .iter()
            .flat_map(|&[a, b, c, d]| [[a, b, c], [a, c, d]])
            .map(|triangle: [u32; 3]| if inverted { [triangle[0], triangle[2], triangle[1]] } else { triangle })
            .collect();
        TriMesh { positions, triangles }
    }

    fn filled(mesh: &TriMesh, grid: &Grid) -> usize {
        occupancy(mesh, grid).into_iter().filter(|&inside| inside).count()
    }

    #[test]
    fn overlapping_parts_stay_solid() {
        let grid = Grid::over([0.0; 3], [3.0, 2.0, 2.0], 30);
        let mut pair = cube([0.0; 3], [2.0; 3], false);
        pair.append(&cube([1.0, 0.0, 0.0], [3.0, 2.0, 2.0], false));
        let union = cube([0.0; 3], [3.0, 2.0, 2.0], false);
        assert_eq!(filled(&pair, &grid), filled(&union, &grid));
    }

    #[test]
    fn inverted_inner_shell_is_a_cavity_and_a_lone_inverted_body_is_solid() {
        let grid = Grid::over([0.0; 3], [4.0; 3], 40);
        let outer = cube([0.0; 3], [4.0; 3], false);
        let mut hollow = outer.clone();
        hollow.append(&cube([1.0; 3], [3.0; 3], true));
        let cavity = filled(&cube([1.0; 3], [3.0; 3], false), &grid);
        assert_eq!(filled(&hollow, &grid), filled(&outer, &grid) - cavity);
        assert_eq!(filled(&cube([0.0; 3], [4.0; 3], true), &grid), filled(&outer, &grid));
    }
}
