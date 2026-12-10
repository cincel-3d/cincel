//! Seeded 3D gradient noise (Perlin's improved noise), so a seed always gives the same surface.

const TABLE_SIZE: usize = 256;

/// The twelve edge directions of a cube, Perlin's gradient set.
const GRADIENTS: [[f64; 3]; 12] = [
    [1.0, 1.0, 0.0],
    [-1.0, 1.0, 0.0],
    [1.0, -1.0, 0.0],
    [-1.0, -1.0, 0.0],
    [1.0, 0.0, 1.0],
    [-1.0, 0.0, 1.0],
    [1.0, 0.0, -1.0],
    [-1.0, 0.0, -1.0],
    [0.0, 1.0, 1.0],
    [0.0, -1.0, 1.0],
    [0.0, 1.0, -1.0],
    [0.0, -1.0, -1.0],
];

#[derive(Debug, Clone)]
pub struct Noise {
    permutation: [u8; TABLE_SIZE * 2],
}

impl Noise {
    pub fn new(seed: u32) -> Self {
        let mut order: [u8; TABLE_SIZE] = std::array::from_fn(|index| index as u8);
        let mut state = u64::from(seed) ^ 0x9E37_79B9_7F4A_7C15;
        for index in (1..TABLE_SIZE).rev() {
            state = split_mix(state);
            order.swap(index, (state % (index as u64 + 1)) as usize);
        }
        Self { permutation: std::array::from_fn(|index| order[index % TABLE_SIZE]) }
    }

    /// Smooth noise in about [-1, 1], with features about one unit apart.
    pub fn at(&self, point: [f64; 3]) -> f64 {
        let cell = point.map(f64::floor);
        let local = [0, 1, 2].map(|axis| point[axis] - cell[axis]);
        let corner = cell.map(|value| value.rem_euclid(TABLE_SIZE as f64) as usize);
        let fade = local.map(|t| t * t * t * (t * (t * 6.0 - 15.0) + 10.0));
        let mut along_x = [0.0; 4];
        for (index, value) in along_x.iter_mut().enumerate() {
            let (dy, dz) = (index & 1, index >> 1);
            let low = self.contribution(corner, local, [0, dy, dz]);
            let high = self.contribution(corner, local, [1, dy, dz]);
            *value = low + fade[0] * (high - low);
        }
        let near = along_x[0] + fade[1] * (along_x[1] - along_x[0]);
        let far = along_x[2] + fade[1] * (along_x[3] - along_x[2]);
        near + fade[2] * (far - near)
    }

    fn contribution(&self, corner: [usize; 3], local: [f64; 3], step: [usize; 3]) -> f64 {
        let hash = |axis: usize, previous: usize| {
            usize::from(self.permutation[(corner[axis] + step[axis]) % TABLE_SIZE + previous])
        };
        let gradient = GRADIENTS[hash(2, hash(1, hash(0, 0))) % GRADIENTS.len()];
        (0..3).map(|axis| gradient[axis] * (local[axis] - step[axis] as f64)).sum()
    }
}

fn split_mix(state: u64) -> u64 {
    let mut z = state.wrapping_add(0x9E37_79B9_7F4A_7C15);
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^ (z >> 31)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn noise_is_zero_on_lattice_points_bounded_and_seeded() {
        let noise = Noise::new(7);
        assert_eq!(noise.at([3.0, -2.0, 5.0]), 0.0);
        let samples: Vec<f64> =
            (0..2000).map(|i| noise.at([i as f64 * 0.37, i as f64 * 0.11, i as f64 * 0.23])).collect();
        assert!(samples.iter().all(|value| value.abs() <= 1.5));
        assert!(samples.iter().any(|value| value.abs() > 0.2), "noise is not flat");
        assert_ne!(Noise::new(8).at([0.5, 0.5, 0.5]), noise.at([0.5, 0.5, 0.5]));
    }
}
