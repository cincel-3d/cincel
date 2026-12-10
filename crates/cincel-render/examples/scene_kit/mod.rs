//! Hand-built meshes (box, cylinder, UV sphere) and a small sample assembly, for the examples and
//! integration tests. Triangles wind counter-clockwise seen from outside, as `cincel_scene` requires.

#![allow(dead_code)] // Each example and test uses a different subset.

use cincel_scene::{FaceGroup, Material, Part, Scene, TriangleMesh, Units};
use std::f64::consts::{PI, TAU};

pub type Point = [f64; 3];

/// Mesh resolution of the sample assembly.
#[derive(Clone, Copy)]
pub struct Detail {
    pub cylinder_segments: u32,
    pub sphere_rings: u32,
    pub sphere_segments: u32,
}

pub const PREVIEW_DETAIL: Detail = Detail { cylinder_segments: 48, sphere_rings: 16, sphere_segments: 32 };

/// Body on a base plate, a barrel through the body along X, a knob on top and a post at the
/// back-right (+X, +Y) corner, which makes each view's orientation easy to check.
pub fn sample_scene(detail: Detail) -> Scene {
    let parts = vec![
        box_part("base", [-60.0, -40.0, 0.0], [60.0, 40.0, 10.0], [0.56, 0.61, 0.69]),
        box_part("body", [-35.0, -25.0, 10.0], [35.0, 25.0, 60.0], [0.93, 0.56, 0.26]),
        cylinder_part("barrel", [-80.0, 0.0, 35.0], Axis::X, 12.0, 160.0, detail.cylinder_segments, [0.42, 0.6, 0.86]),
        sphere_part("knob", [0.0, 0.0, 72.0], 12.0, detail, [0.4, 0.74, 0.44]),
        cylinder_part("post", [45.0, 28.0, 10.0], Axis::Z, 7.0, 30.0, detail.cylinder_segments, [0.86, 0.77, 0.33]),
    ];
    Scene { units: Units::Millimeter, parts }
}

pub fn material(color: [f32; 3]) -> Material {
    Material { base_color: [color[0], color[1], color[2], 1.0], ..Material::default() }
}

fn flat(label: &str) -> FaceGroup {
    FaceGroup { label: label.into(), smooth: false }
}

pub fn box_part(name: &str, minimum: Point, maximum: Point, color: [f32; 3]) -> Part {
    let center = [0, 1, 2].map(|axis| (minimum[axis] + maximum[axis]) * 0.5);
    let half = [0, 1, 2].map(|axis| (maximum[axis] - minimum[axis]) * 0.5);
    // (outward axis, sign, u axis, v axis) with u × v pointing outward.
    let faces = [(0, 1.0, 1, 2), (0, -1.0, 2, 1), (1, 1.0, 2, 0), (1, -1.0, 0, 2), (2, 1.0, 0, 1), (2, -1.0, 1, 0)];
    let labels = ["+x", "-x", "+y", "-y", "+z", "-z"];
    let mut mesh = TriangleMesh::default();
    for (face, &(normal_axis, sign, u, v)) in faces.iter().enumerate() {
        let first = mesh.positions.len() as u32;
        for (along_u, along_v) in [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
            let mut corner = center;
            corner[normal_axis] += sign * half[normal_axis];
            corner[u] += along_u * half[u];
            corner[v] += along_v * half[v];
            mesh.positions.push(corner);
        }
        mesh.triangles.extend([[first, first + 1, first + 2], [first, first + 2, first + 3]]);
        mesh.triangle_faces.extend([face as u32; 2]);
    }
    let faces = labels.iter().map(|label| flat(label)).collect();
    Part { name: name.into(), mesh, faces, material: material(color) }
}

#[derive(Clone, Copy)]
pub enum Axis {
    X,
    Y,
    Z,
}

/// Unit vectors (u, v, axis) with u × v = axis.
fn frame(axis: Axis) -> [Point; 3] {
    match axis {
        Axis::X => [[0.0, 1.0, 0.0], [0.0, 0.0, 1.0], [1.0, 0.0, 0.0]],
        Axis::Y => [[0.0, 0.0, 1.0], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]],
        Axis::Z => [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]],
    }
}

fn offset(origin: Point, terms: &[(Point, f64)]) -> Point {
    let mut point = origin;
    for (direction, amount) in terms {
        for axis in 0..3 {
            point[axis] += direction[axis] * amount;
        }
    }
    point
}

/// Cylinder from `base_center` along `axis`; smooth side, flat caps.
pub fn cylinder_part(
    name: &str,
    base_center: Point,
    axis: Axis,
    radius: f64,
    length: f64,
    segments: u32,
    color: [f32; 3],
) -> Part {
    let [u, v, along] = frame(axis);
    let mut mesh = TriangleMesh::default();
    for end in [0.0, length] {
        for segment in 0..segments {
            let angle = TAU * f64::from(segment) / f64::from(segments);
            mesh.positions
                .push(offset(base_center, &[(u, radius * angle.cos()), (v, radius * angle.sin()), (along, end)]));
        }
    }
    let bottom_center = mesh.positions.len() as u32;
    mesh.positions.push(base_center);
    mesh.positions.push(offset(base_center, &[(along, length)]));
    let top_center = bottom_center + 1;
    for segment in 0..segments {
        let next = (segment + 1) % segments;
        let (bottom, bottom_next, top, top_next) = (segment, next, segment + segments, next + segments);
        mesh.triangles.extend([[bottom, bottom_next, top_next], [bottom, top_next, top]]);
        mesh.triangles.push([top_center, top, top_next]);
        mesh.triangles.push([bottom_center, bottom_next, bottom]);
        mesh.triangle_faces.extend([0, 0, 1, 2]);
    }
    let faces = vec![FaceGroup { label: "side".into(), smooth: true }, flat("top"), flat("bottom")];
    Part { name: name.into(), mesh, faces, material: material(color) }
}

/// UV sphere with single pole vertices and one smooth face group.
pub fn sphere_part(name: &str, center: Point, radius: f64, detail: Detail, color: [f32; 3]) -> Part {
    let (rings, segments) = (detail.sphere_rings, detail.sphere_segments);
    let mut mesh = TriangleMesh::default();
    mesh.positions.push(offset(center, &[([0.0, 0.0, 1.0], radius)]));
    for ring in 1..rings {
        let polar = PI * f64::from(ring) / f64::from(rings);
        for segment in 0..segments {
            let azimuth = TAU * f64::from(segment) / f64::from(segments);
            let direction = [polar.sin() * azimuth.cos(), polar.sin() * azimuth.sin(), polar.cos()];
            mesh.positions.push(offset(center, &[(direction, radius)]));
        }
    }
    let south = mesh.positions.len() as u32;
    mesh.positions.push(offset(center, &[([0.0, 0.0, 1.0], -radius)]));
    let ring_vertex = |ring: u32, segment: u32| 1 + (ring - 1) * segments + segment % segments;
    for segment in 0..segments {
        mesh.triangles.push([0, ring_vertex(1, segment), ring_vertex(1, segment + 1)]);
        mesh.triangles.push([ring_vertex(rings - 1, segment), south, ring_vertex(rings - 1, segment + 1)]);
        for ring in 1..rings - 1 {
            let (a, b) = (ring_vertex(ring, segment), ring_vertex(ring + 1, segment));
            let (c, d) = (ring_vertex(ring + 1, segment + 1), ring_vertex(ring, segment + 1));
            mesh.triangles.extend([[a, b, c], [a, c, d]]);
        }
    }
    mesh.triangle_faces = vec![0; mesh.triangles.len()];
    let faces = vec![FaceGroup { label: "surface".into(), smooth: true }];
    Part { name: name.into(), mesh, faces, material: material(color) }
}

pub fn triangle_count(scene: &Scene) -> usize {
    scene.parts.iter().map(|part| part.mesh.triangles.len()).sum()
}
