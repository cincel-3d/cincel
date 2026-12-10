//! The port must give meshoptimizer's exact output: same kept triangles, same error bits, on
//! meshes with seams, borders, hard edges and noise, at several targets.

use meshopt::{SimplifyOptions, VertexDataAdapter, simplify_with_attributes_and_locks, typed_to_bytes};

/// Normal, texture coordinate and color, weighted as Cincel's level-of-detail export weighs them.
const WEIGHTS: [f32; 9] = [0.5, 0.5, 0.5, 1.0, 1.0, 0.5, 0.5, 0.5, 0.5];
const RATIOS: [f32; 4] = [0.75, 0.5, 0.2, 0.05];
const ERROR_LIMITS: [f32; 3] = [0.005, 0.02, 1.0];

struct Mesh {
    positions: Vec<[f32; 3]>,
    attributes: Vec<f32>,
    indices: Vec<u32>,
}

impl Mesh {
    fn push(&mut self, position: [f32; 3], normal: [f32; 3], uv: [f32; 2], color: [f32; 4]) -> u32 {
        self.positions.push(position);
        self.attributes.extend(normal.into_iter().chain(uv).chain(color));
        self.positions.len() as u32 - 1
    }
}

/// Small deterministic noise so meshes are not perfectly regular.
fn noise(seed: u32) -> f32 {
    let mut x = seed.wrapping_mul(0x9E37_79B9) ^ 0x85EB_CA6B;
    x ^= x >> 15;
    x = x.wrapping_mul(0x2C1B_3C6D);
    x ^= x >> 12;
    (x & 0xFFFF) as f32 / 65535.0 - 0.5
}

/// A UV sphere whose texture wraps around: the seam column is duplicated with u = 0 and u = 1.
fn sphere(rings: u32, segments: u32) -> Mesh {
    let mut mesh = Mesh { positions: vec![], attributes: vec![], indices: vec![] };
    for ring in 0..=rings {
        for segment in 0..=segments {
            let (theta, phi) = (
                std::f32::consts::PI * ring as f32 / rings as f32,
                std::f32::consts::TAU * (segment % segments) as f32 / segments as f32,
            );
            let normal = [theta.sin() * phi.cos(), theta.sin() * phi.sin(), theta.cos()];
            let radius = 1.0 + 0.05 * noise(ring * 1000 + segment % segments);
            let position = normal.map(|value| value * radius);
            mesh.push(
                position,
                normal,
                [segment as f32 / segments as f32, ring as f32 / rings as f32],
                [0.8, 0.2, ring as f32 / rings as f32, 1.0],
            );
        }
    }
    let row = segments + 1;
    for ring in 0..rings {
        for segment in 0..segments {
            let (a, b, c, d) = (
                ring * row + segment,
                ring * row + segment + 1,
                (ring + 1) * row + segment,
                (ring + 1) * row + segment + 1,
            );
            mesh.indices.extend([a, c, b, b, c, d]);
        }
    }
    mesh
}

/// An open height field: a border all around, colors in bands that split vertices along lines.
fn terrain(size: u32) -> Mesh {
    let mut mesh = Mesh { positions: vec![], attributes: vec![], indices: vec![] };
    for y in 0..=size {
        for x in 0..=size {
            let height = 0.3 * ((x as f32 * 0.4).sin() + (y as f32 * 0.3).cos()) + 0.02 * noise(y * 977 + x);
            mesh.push(
                [x as f32, y as f32, height],
                [0.0, 0.0, 1.0],
                [x as f32 / size as f32, y as f32 / size as f32],
                [height, 0.5, 0.5, 1.0],
            );
        }
    }
    let row = size + 1;
    for y in 0..size {
        for x in 0..size {
            let (a, b, c, d) = (y * row + x, y * row + x + 1, (y + 1) * row + x, (y + 1) * row + x + 1);
            mesh.indices.extend([a, b, c, b, d, c]);
        }
    }
    mesh
}

/// A capped cylinder with hard rims: wall and cap vertices share positions but not normals.
fn cylinder(segments: u32, rows: u32) -> Mesh {
    let mut mesh = Mesh { positions: vec![], attributes: vec![], indices: vec![] };
    let ring = |mesh: &mut Mesh, z: f32, normal_z: Option<f32>, row: u32| -> Vec<u32> {
        (0..segments)
            .map(|segment| {
                let angle = std::f32::consts::TAU * segment as f32 / segments as f32;
                let (x, y) = (angle.cos(), angle.sin());
                let normal = normal_z.map_or([x, y, 0.0], |nz| [0.0, 0.0, nz]);
                let wobble = 1.0 + 0.03 * noise(row * 4099 + segment);
                mesh.push(
                    [x * wobble, y * wobble, z],
                    normal,
                    [segment as f32 / segments as f32, z],
                    [0.3, 0.6, 0.9, 1.0],
                )
            })
            .collect()
    };
    let walls: Vec<Vec<u32>> =
        (0..=rows).map(|row| ring(&mut mesh, row as f32 / rows as f32 * 3.0, None, row)).collect();
    for row in 0..rows as usize {
        for segment in 0..segments as usize {
            let next = (segment + 1) % segments as usize;
            let (a, b, c, d) = (walls[row][segment], walls[row][next], walls[row + 1][segment], walls[row + 1][next]);
            mesh.indices.extend([a, b, c, b, d, c]);
        }
    }
    for (row, normal_z, z) in [(0u32, -1.0f32, 0.0f32), (rows, 1.0, 3.0)] {
        let rim = ring(&mut mesh, z, Some(normal_z), row);
        let center = mesh.push([0.0, 0.0, z], [0.0, 0.0, normal_z], [0.5, 0.5], [0.3, 0.6, 0.9, 1.0]);
        for segment in 0..segments as usize {
            let (a, b) = (rim[segment], rim[(segment + 1) % segments as usize]);
            mesh.indices.extend(if normal_z > 0.0 { [center, a, b] } else { [center, b, a] });
        }
    }
    mesh
}

fn original(mesh: &Mesh, target: usize, limit: f32) -> (Vec<u32>, f32) {
    let vertices = VertexDataAdapter::new(typed_to_bytes(&mesh.positions), 12, 0).unwrap();
    let locks = vec![false; mesh.positions.len()];
    let mut error = 0.0f32;
    let indices = simplify_with_attributes_and_locks(
        &mesh.indices,
        &vertices,
        &mesh.attributes,
        &WEIGHTS,
        WEIGHTS.len() * 4,
        &locks,
        target,
        limit,
        SimplifyOptions::None,
        Some(&mut error),
    );
    (indices, error)
}

fn assert_matches(name: &str, mesh: &Mesh) {
    for ratio in RATIOS {
        for limit in ERROR_LIMITS {
            let target = ((mesh.indices.len() / 3) as f32 * ratio) as usize * 3;
            let (expected, expected_error) = original(mesh, target, limit);
            let port =
                cincel_simplify::simplify(&mesh.indices, &mesh.positions, &mesh.attributes, &WEIGHTS, target, limit);
            assert_eq!(port.indices, expected, "{name}: indices differ at ratio {ratio}, limit {limit}");
            assert_eq!(
                port.error.to_bits(),
                expected_error.to_bits(),
                "{name}: error {} vs {expected_error} at ratio {ratio}, limit {limit}",
                port.error
            );
            // Without an error limit the target must be reached, or the comparison proves little.
            if limit >= 1.0 {
                assert!(
                    port.indices.len() <= target,
                    "{name}: kept {} of {} indices, target {target}",
                    port.indices.len(),
                    mesh.indices.len()
                );
            }
        }
    }
}

#[test]
fn sphere_with_texture_seam() {
    assert_matches("sphere", &sphere(24, 32));
}

#[test]
fn terrain_with_open_border() {
    assert_matches("terrain", &terrain(40));
}

#[test]
fn cylinder_with_hard_rims() {
    assert_matches("cylinder", &cylinder(28, 12));
}

#[test]
fn without_attributes() {
    let mesh = sphere(20, 24);
    let vertices = VertexDataAdapter::new(typed_to_bytes(&mesh.positions), 12, 0).unwrap();
    let mut error = 0.0f32;
    let expected = meshopt::simplify(
        &mesh.indices,
        &vertices,
        mesh.indices.len() / 4 / 3 * 3,
        1.0,
        SimplifyOptions::None,
        Some(&mut error),
    );
    let port = cincel_simplify::simplify(&mesh.indices, &mesh.positions, &[], &[], mesh.indices.len() / 4 / 3 * 3, 1.0);
    assert_eq!(port.indices, expected);
    assert_eq!(port.error.to_bits(), error.to_bits());
}
