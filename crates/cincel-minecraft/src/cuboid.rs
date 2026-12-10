//! Axis-aligned boxes and the two booleans Minecraft models can still hold as boxes: a box minus
//! a box is at most six boxes, and two boxes meet in one.

/// Sizes below this are slivers left by touching faces, not geometry (scene units).
const SLIVER: f64 = 1e-6;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Cuboid {
    pub low: [f64; 3],
    pub high: [f64; 3],
}

impl Cuboid {
    /// The box from `low` to `high`; `None` when it has no volume.
    pub fn new(low: [f64; 3], high: [f64; 3]) -> Option<Self> {
        (0..3).all(|axis| high[axis] - low[axis] > SLIVER).then_some(Self { low, high })
    }

    pub fn center(&self) -> [f64; 3] {
        [0, 1, 2].map(|axis| (self.low[axis] + self.high[axis]) / 2.0)
    }

    pub fn size(&self) -> [f64; 3] {
        [0, 1, 2].map(|axis| self.high[axis] - self.low[axis])
    }

    pub fn intersection(&self, other: &Cuboid) -> Option<Cuboid> {
        Cuboid::new(
            [0, 1, 2].map(|axis| self.low[axis].max(other.low[axis])),
            [0, 1, 2].map(|axis| self.high[axis].min(other.high[axis])),
        )
    }

    /// `self` without `tool`: slabs peeled off axis by axis, so the pieces never overlap.
    pub fn minus(&self, tool: &Cuboid) -> Vec<Cuboid> {
        let Some(hole) = self.intersection(tool) else { return vec![*self] };
        let mut pieces = Vec::new();
        let mut rest = *self;
        for axis in 0..3 {
            let mut below = rest;
            below.high[axis] = hole.low[axis];
            let mut above = rest;
            above.low[axis] = hole.high[axis];
            pieces.extend([below, above].into_iter().filter_map(|piece| Cuboid::new(piece.low, piece.high)));
            rest.low[axis] = hole.low[axis];
            rest.high[axis] = hole.high[axis];
        }
        pieces
    }
}

/// Every box of `targets` with every box of `tools` taken away.
pub fn subtract(targets: Vec<Cuboid>, tools: &[Cuboid]) -> Vec<Cuboid> {
    tools.iter().fold(targets, |pieces, tool| pieces.iter().flat_map(|piece| piece.minus(tool)).collect())
}

/// Where the union of `first` meets the union of `second`, as boxes that may overlap.
pub fn intersect(first: &[Cuboid], second: &[Cuboid]) -> Vec<Cuboid> {
    first.iter().flat_map(|a| second.iter().filter_map(move |b| a.intersection(b))).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn volume(boxes: &[Cuboid]) -> f64 {
        boxes.iter().map(|cuboid| cuboid.size().iter().product::<f64>()).sum()
    }

    #[test]
    fn a_hole_through_a_block_leaves_four_walls_with_the_right_volume() {
        let block = Cuboid::new([0.0; 3], [16.0, 16.0, 16.0]).unwrap();
        let hole = Cuboid::new([4.0, 4.0, -1.0], [12.0, 12.0, 17.0]).unwrap();
        let walls = subtract(vec![block], &[hole]);
        assert_eq!(walls.len(), 4);
        assert_eq!(volume(&walls), 16.0 * 16.0 * 16.0 - 8.0 * 8.0 * 16.0);
    }

    #[test]
    fn a_corner_notch_and_a_miss() {
        let block = Cuboid::new([0.0; 3], [10.0, 10.0, 10.0]).unwrap();
        let notch = Cuboid::new([5.0, 5.0, 5.0], [20.0, 20.0, 20.0]).unwrap();
        assert_eq!(volume(&block.minus(&notch)), 1000.0 - 125.0);
        let far = Cuboid::new([50.0; 3], [60.0; 3]).unwrap();
        assert_eq!(block.minus(&far), vec![block]);
        assert_eq!(intersect(&[block], &[notch]), vec![Cuboid::new([5.0; 3], [10.0; 3]).unwrap()]);
    }
}
