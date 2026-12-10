//! Fillets and chamfers through monstertruck's rolling-ball pass, on edges picked by where
//! their midpoint lies (monstertruck has no provenance to name them by).

use crate::brep::kernel::Failure;
use monstertruck::modeling::{
    BoundedCurve, Edge, FilletOptions, FilletProfile, ParametricCurve, Point3, Shell, Solid, fillet_edges,
};
use std::collections::HashSet;

/// Distance (mm) within which an edge midpoint counts as lying on a sought line or circle.
pub const SELECTION_TOLERANCE: f64 = 1e-6;

pub fn near(a: f64, b: f64) -> bool {
    (a - b).abs() <= SELECTION_TOLERANCE
}

/// Distance of `point` from the axis through (x, y) parallel to z.
pub fn radial_distance_z(point: Point3, [x, y]: [f64; 2]) -> f64 {
    (point.x - x).hypot(point.y - y)
}

fn midpoint(edge: &Edge) -> Point3 {
    let curve = edge.oriented_curve();
    let (start, end) = curve.range_tuple();
    curve.subs((start + end) / 2.0)
}

/// Every distinct edge of `shell` whose midpoint satisfies `selects`.
fn matching_edges(shell: &Shell, selects: &impl Fn(Point3) -> bool) -> Vec<Edge> {
    let mut seen = HashSet::new();
    shell.edge_iter().filter(|edge| seen.insert(edge.id()) && selects(midpoint(edge))).collect()
}

pub fn fillet(solid: Solid, selects: impl Fn(Point3) -> bool, radius: f64) -> Result<Solid, Failure> {
    blend(solid, selects, FilletOptions::constant(radius))
}

/// A chamfer is the rolling ball's flat profile: on a right-angled edge it cuts `distance` back on each face.
pub fn chamfer(solid: Solid, selects: impl Fn(Point3) -> bool, distance: f64) -> Result<Solid, Failure> {
    blend(solid, selects, FilletOptions::constant(distance).with_profile(FilletProfile::Chamfer))
}

fn blend(solid: Solid, selects: impl Fn(Point3) -> bool, options: FilletOptions) -> Result<Solid, Failure> {
    let mut shells = solid.into_boundaries();
    let mut blended_edges = 0;
    for shell in &mut shells {
        let edges = matching_edges(shell, &selects);
        if edges.is_empty() {
            continue;
        }
        blended_edges += edges.len();
        fillet_edges(shell, &edges, Some(&options)).map_err(|error| Failure::Refused(format!("fillet: {error}")))?;
    }
    if blended_edges == 0 {
        return Err(Failure::Error("ninguna arista coincide con la selección".to_owned()));
    }
    Solid::try_new(shells).map_err(|error| Failure::Error(format!("sólido tras el redondeo: {error}")))
}
