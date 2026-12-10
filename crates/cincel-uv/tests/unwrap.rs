//! Unwraps the shapes scripts build most (boxes, cylinders, spheres, cut and extruded parts) and
//! checks what a texture artist would: everything inside the atlas, no chart over another, little
//! stretch, and most of the atlas used.

use cincel_kernel::{Axis, BoxSpec, CylinderSpec, ExtrudeSpec, Resolution, SphereSpec, cut_many};
use cincel_scene::TriangleMesh;
use cincel_uv::{Unwrap, UnwrapOptions, unwrap};

/// Pixels of the check raster; overlaps smaller than one of these are not seen.
const RASTER: usize = 512;

fn mesh_of(solid: &cincel_kernel::Solid) -> TriangleMesh {
    solid.to_part("part", Default::default()).mesh
}

fn shapes() -> Vec<(&'static str, TriangleMesh)> {
    let resolution = Resolution::default();
    let cylinder = CylinderSpec { radius_bottom: 10.0, radius_top: 10.0, height: 40.0, axis: Axis::Z };
    let cone = CylinderSpec { radius_bottom: 15.0, radius_top: 0.0, height: 30.0, axis: Axis::Z };
    let block = BoxSpec { size: [60.0, 40.0, 20.0] }.build("block").unwrap();
    let hole = CylinderSpec { radius_bottom: 8.0, radius_top: 8.0, height: 50.0, axis: Axis::Z };
    let ring = ExtrudeSpec {
        outline: vec![[0.0, 0.0], [50.0, 0.0], [50.0, 50.0], [0.0, 50.0]],
        holes: vec![vec![[15.0, 15.0], [15.0, 35.0], [35.0, 35.0], [35.0, 15.0]]],
        height: 5.0,
    };
    vec![
        ("box", mesh_of(&BoxSpec { size: [10.0, 20.0, 30.0] }.build("box").unwrap())),
        ("cylinder", mesh_of(&cylinder.build("cylinder", &resolution).unwrap())),
        ("cone", mesh_of(&cone.build("cone", &resolution).unwrap())),
        ("sphere", mesh_of(&SphereSpec { radius: 20.0 }.build("sphere", &resolution).unwrap())),
        ("drilled block", mesh_of(&cut_many(&block, &[hole.build("hole", &resolution).unwrap()]).unwrap())),
        ("square ring", mesh_of(&ring.build("ring").unwrap())),
    ]
}

#[test]
fn every_shape_unwraps_without_overlap_or_stretch() {
    for (name, mesh) in shapes() {
        let started = std::time::Instant::now();
        let result = unwrap(&mesh, UnwrapOptions::default());
        let took = started.elapsed();
        println!(
            "{name}: {} tris {} charts stretch {:.3} worst {:.3} fill {:.0}% {:?}",
            mesh.triangles.len(),
            result.chart_count,
            result.mean_stretch,
            result.worst_stretch,
            result.fill * 100.0,
            took
        );
        assert!(inside_atlas(&result), "{name}: a coordinate left 0..1");
        assert_eq!(overlapping_pixels(&result), 0, "{name}: charts overlap");
        assert!(result.mean_stretch < 1.08, "{name}: stretch {}", result.mean_stretch);
        assert!(result.fill > 0.4, "{name}: only {:.0}% of the atlas used", result.fill * 100.0);
    }
}

#[test]
#[ignore = "timing only"]
fn a_fine_sphere_unwraps_in_reasonable_time() {
    let sphere = SphereSpec { radius: 200.0 }.build("sphere", &Resolution::default()).unwrap();
    let mesh = mesh_of(&sphere);
    let started = std::time::Instant::now();
    let result = unwrap(&mesh, UnwrapOptions::default());
    println!(
        "{} tris {} charts fill {:.0}% {:?}",
        mesh.triangles.len(),
        result.chart_count,
        result.fill * 100.0,
        started.elapsed()
    );
}

#[test]
fn a_box_keeps_its_six_sides_as_six_charts() {
    let result = unwrap(&mesh_of(&BoxSpec { size: [10.0, 20.0, 30.0] }.build("box").unwrap()), Default::default());
    assert_eq!(result.chart_count, 6);
    assert!((result.mean_stretch - 1.0).abs() < 1e-6);
}

fn inside_atlas(result: &Unwrap) -> bool {
    result.corner_uvs.iter().flatten().flatten().all(|value| (0.0..=1.0).contains(value))
}

/// Pixel centers strictly inside more than one triangle.
fn overlapping_pixels(result: &Unwrap) -> usize {
    let mut covered = vec![0u8; RASTER * RASTER];
    for triangle in &result.corner_uvs {
        let points = triangle.map(|[u, v]| [f64::from(u) * RASTER as f64, f64::from(v) * RASTER as f64]);
        let low = points.iter().fold([f64::MAX; 2], |low, p| [low[0].min(p[0]), low[1].min(p[1])]);
        let high = points.iter().fold([f64::MIN; 2], |high, p| [high[0].max(p[0]), high[1].max(p[1])]);
        for row in (low[1].floor().max(0.0) as usize)..(high[1].ceil() as usize).min(RASTER) {
            for column in (low[0].floor().max(0.0) as usize)..(high[0].ceil() as usize).min(RASTER) {
                if strictly_inside(points, [column as f64 + 0.5, row as f64 + 0.5]) {
                    covered[row * RASTER + column] += 1;
                }
            }
        }
    }
    covered.iter().filter(|count| **count > 1).count()
}

fn strictly_inside([a, b, c]: [[f64; 2]; 3], p: [f64; 2]) -> bool {
    let side =
        |from: [f64; 2], to: [f64; 2]| (to[0] - from[0]) * (p[1] - from[1]) - (p[0] - from[0]) * (to[1] - from[1]);
    let (first, second, third) = (side(a, b), side(b, c), side(c, a));
    let margin = 1e-6;
    (first > margin && second > margin && third > margin) || (first < -margin && second < -margin && third < -margin)
}
