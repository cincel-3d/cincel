//! Hand-built shapes and the two-part sample scene, shared by the export example and the integration
//! tests so both check the same geometry without depending on the modeling kernel.

use cincel_scene::{FaceGroup, Material, Part, Scene, TriangleMesh, Units};
use std::f64::consts::TAU;

/// Lowest corner of the sample base, in millimeters; chosen asymmetric so axis mix-ups show.
pub const BASE_MINIMUM: [f64; 3] = [1.0, 2.0, 3.0];
pub const BASE_SIZE: [f64; 3] = [40.0, 30.0, 10.0];
const KNOB_RADIUS: f64 = 8.0;
const KNOB_HEIGHT: f64 = 12.0;
const CYLINDER_SEGMENTS: u32 = 32;

/// A gray base block with a red metallic knob on top, in millimeters.
pub fn two_part_scene() -> Scene {
    let knob_bottom_center =
        [BASE_MINIMUM[0] + BASE_SIZE[0] / 2.0, BASE_MINIMUM[1] + BASE_SIZE[1] / 2.0, BASE_MINIMUM[2] + BASE_SIZE[2]];
    let knob_material = Material { base_color: [0.8, 0.1, 0.1, 1.0], metallic: 1.0, roughness: 0.3 };
    Scene {
        units: Units::Millimeter,
        parts: vec![
            cuboid("base", BASE_MINIMUM, BASE_SIZE, Material::default()),
            cylinder("knob", knob_bottom_center, KNOB_RADIUS, KNOB_HEIGHT, knob_material),
        ],
    }
}

/// Axis-aligned box with six flat labeled faces. Corner `i` sits at `minimum + size * (i & 1, i >> 1 & 1, i >> 2 & 1)`.
pub fn cuboid(name: &str, minimum: [f64; 3], size: [f64; 3], material: Material) -> Part {
    let positions = (0..8)
        .map(|corner| [0, 1, 2].map(|axis| minimum[axis] + size[axis] * f64::from((corner >> axis) & 1)))
        .collect();
    let quads: [(&str, [u32; 4]); 6] = [
        ("bottom", [0, 2, 3, 1]),
        ("top", [4, 5, 7, 6]),
        ("front", [0, 1, 5, 4]),
        ("back", [2, 6, 7, 3]),
        ("left", [0, 4, 6, 2]),
        ("right", [1, 3, 7, 5]),
    ];
    let mut mesh = TriangleMesh { positions, ..TriangleMesh::default() };
    for (face, (_, [a, b, c, d])) in (0u32..).zip(quads) {
        mesh.triangles.extend([[a, b, c], [a, c, d]]);
        mesh.triangle_faces.extend([face, face]);
    }
    let faces = quads.iter().map(|(label, _)| FaceGroup { label: (*label).to_owned(), smooth: false }).collect();
    Part { name: name.to_owned(), mesh, faces, material }
}

/// Upright cylinder with flat caps and a smooth wall, standing on `bottom_center`.
pub fn cylinder(name: &str, bottom_center: [f64; 3], radius: f64, height: f64, material: Material) -> Part {
    let [center_x, center_y, bottom_z] = bottom_center;
    let ring_point = |segment: u32, z: f64| {
        let angle = TAU * f64::from(segment) / f64::from(CYLINDER_SEGMENTS);
        [center_x + radius * angle.cos(), center_y + radius * angle.sin(), z]
    };
    let mut positions: Vec<[f64; 3]> = (0..CYLINDER_SEGMENTS).map(|segment| ring_point(segment, bottom_z)).collect();
    positions.extend((0..CYLINDER_SEGMENTS).map(|segment| ring_point(segment, bottom_z + height)));
    positions.extend([bottom_center, [center_x, center_y, bottom_z + height]]);

    let (bottom_hub, top_hub) = (2 * CYLINDER_SEGMENTS, 2 * CYLINDER_SEGMENTS + 1);
    let mut mesh = TriangleMesh { positions, ..TriangleMesh::default() };
    for segment in 0..CYLINDER_SEGMENTS {
        let next = (segment + 1) % CYLINDER_SEGMENTS;
        let (bottom, bottom_next) = (segment, next);
        let (top, top_next) = (CYLINDER_SEGMENTS + segment, CYLINDER_SEGMENTS + next);
        mesh.triangles.extend([[bottom_hub, bottom_next, bottom], [top_hub, top, top_next]]);
        mesh.triangles.extend([[bottom, bottom_next, top_next], [bottom, top_next, top]]);
        mesh.triangle_faces.extend([0, 1, 2, 2]);
    }
    let faces = vec![
        FaceGroup { label: "bottom".into(), smooth: false },
        FaceGroup { label: "top".into(), smooth: false },
        FaceGroup { label: "wall".into(), smooth: true },
    ];
    Part { name: name.to_owned(), mesh, faces, material }
}

/// A UV sphere centered on the origin with one smooth face group: plenty of triangles to work on.
#[allow(dead_code, reason = "used by the level-of-detail and engine-limit tests, not the example")]
pub fn sphere(name: &str, radius: f64, rings: u32, segments: u32) -> Part {
    let mut positions = vec![[0.0, 0.0, radius]];
    for ring in 1..rings {
        let polar = std::f64::consts::PI * f64::from(ring) / f64::from(rings);
        for segment in 0..segments {
            let azimuth = TAU * f64::from(segment) / f64::from(segments);
            positions.push([
                radius * polar.sin() * azimuth.cos(),
                radius * polar.sin() * azimuth.sin(),
                radius * polar.cos(),
            ]);
        }
    }
    positions.push([0.0, 0.0, -radius]);
    let south = positions.len() as u32 - 1;
    let at = |ring: u32, segment: u32| 1 + (ring - 1) * segments + segment % segments;
    let mut triangles = Vec::new();
    for segment in 0..segments {
        triangles.push([0, at(1, segment), at(1, segment + 1)]);
        triangles.push([south, at(rings - 1, segment + 1), at(rings - 1, segment)]);
        for ring in 1..rings - 1 {
            let (a, b, c, d) =
                (at(ring, segment), at(ring, segment + 1), at(ring + 1, segment), at(ring + 1, segment + 1));
            triangles.extend([[a, c, d], [a, d, b]]);
        }
    }
    let triangle_faces = vec![0; triangles.len()];
    let mesh = TriangleMesh { positions, triangles, triangle_faces };
    let faces = vec![FaceGroup { label: "surface".into(), smooth: true }];
    Part { name: name.to_owned(), mesh, faces, material: Material::default() }
}
