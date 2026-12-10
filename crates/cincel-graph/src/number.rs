//! A float with bitwise identity, so nodes holding parameters can be hashed and compared exactly.

use std::hash::{Hash, Hasher};

#[derive(Debug, Clone, Copy)]
pub struct Number(pub f64);

impl Number {
    /// Folds -0.0 into 0.0 so they hash alike; NaN never reaches nodes (inputs are validated first).
    fn canonical_bits(self) -> u64 {
        if self.0 == 0.0 { 0 } else { self.0.to_bits() }
    }
}

impl PartialEq for Number {
    fn eq(&self, other: &Self) -> bool {
        self.canonical_bits() == other.canonical_bits()
    }
}

impl Eq for Number {}

impl Hash for Number {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.canonical_bits().hash(state);
    }
}

pub fn numbers<const N: usize>(values: [f64; N]) -> [Number; N] {
    values.map(Number)
}

pub fn values<const N: usize>(numbers: [Number; N]) -> [f64; N] {
    numbers.map(|number| number.0)
}
