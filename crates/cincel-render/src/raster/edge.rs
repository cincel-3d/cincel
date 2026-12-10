//! Integer edge functions of a triangle with the top-left fill rule, and the exact columns they
//! enclose on each row.

/// Vertex positions snap to 1/256 of a sample.
pub(super) const SUBPIXEL_STEPS: i64 = 256;

/// `value(column, row) = at_origin + column * step_x + row * step_y`, counted in whole samples
/// from the first sample of the triangle's range. A sample is inside when all three values are
/// non-negative.
#[derive(Clone, Copy)]
pub(super) struct EdgeFunction {
    pub at_origin: i64,
    pub step_x: i64,
    pub step_y: i64,
}

/// Twice the signed area of (a, b, point); positive when `point` is on the inner side of a → b.
pub(super) fn edge_value(a: [i64; 2], b: [i64; 2], point: [i64; 2]) -> i64 {
    (b[0] - a[0]) * (point[1] - a[1]) - (b[1] - a[1]) * (point[0] - a[0])
}

impl EdgeFunction {
    /// Edge a → b of a triangle with positive area in y-down coordinates, where top edges run
    /// in +x and left edges in -y. Samples exactly on any other edge belong to the neighboring
    /// triangle, hence the -1 bias.
    pub fn new(a: [i64; 2], b: [i64; 2], origin: [i64; 2]) -> Self {
        let (delta_x, delta_y) = (b[0] - a[0], b[1] - a[1]);
        let is_top_left = delta_y < 0 || (delta_y == 0 && delta_x > 0);
        let bias = if is_top_left { 0 } else { -1 };
        Self {
            at_origin: edge_value(a, b, origin) + bias,
            step_x: -delta_y * SUBPIXEL_STEPS,
            step_y: delta_x * SUBPIXEL_STEPS,
        }
    }
}

/// `floor(value / divisor)` for a value that changes by a fixed step every row, advanced with one
/// addition and one comparison instead of a division per row.
#[derive(Clone, Copy)]
struct FloorStepper {
    quotient: i64,
    remainder: i64,
    divisor: i64,
    quotient_step: i64,
    remainder_step: i64,
}

impl FloorStepper {
    fn new(value: i64, step: i64, divisor: i64) -> Self {
        Self {
            quotient: value.div_euclid(divisor),
            remainder: value.rem_euclid(divisor),
            divisor,
            quotient_step: step.div_euclid(divisor),
            remainder_step: step.rem_euclid(divisor),
        }
    }

    fn advance(&mut self) {
        self.quotient += self.quotient_step;
        self.remainder += self.remainder_step;
        if self.remainder >= self.divisor {
            self.remainder -= self.divisor;
            self.quotient += 1;
        }
    }
}

/// How one edge limits the covered columns of a row.
#[derive(Clone, Copy)]
enum Boundary {
    /// Inside lies at and right of the column.
    FirstColumn(FloorStepper),
    /// Inside lies at and left of the column.
    LastColumn(FloorStepper),
    /// Horizontal edge: a row is wholly inside or outside, by the sign of the edge value.
    Horizontal { value: i64, step_y: i64 },
}

impl Boundary {
    /// Solves `value + column * step_x >= 0` for the column, exactly, in integers.
    fn new(edge: &EdgeFunction) -> Self {
        let EdgeFunction { at_origin, step_x, step_y } = *edge;
        match step_x {
            0 => Self::Horizontal { value: at_origin, step_y },
            // column >= -value / step_x, i.e. ceil(-value / step_x) = floor((step_x - 1 - value) / step_x).
            positive if positive > 0 => Self::FirstColumn(FloorStepper::new(step_x - 1 - at_origin, -step_y, step_x)),
            // column <= value / -step_x.
            negative => Self::LastColumn(FloorStepper::new(at_origin, step_y, -negative)),
        }
    }

    fn advance(&mut self) {
        match self {
            Self::FirstColumn(stepper) | Self::LastColumn(stepper) => stepper.advance(),
            Self::Horizontal { value, step_y } => *value += *step_y,
        }
    }
}

/// Exact covered columns of each row of a triangle, walked row by row from its first row.
pub(super) struct RowSpans {
    boundaries: [Boundary; 3],
    last_column: i64,
}

impl RowSpans {
    /// Spans from row `first_row` of the triangle on: moving an edge down a row adds `step_y` to
    /// its value, so starting late gives the same exact spans as walking down from row 0.
    pub fn starting_at(edges: &[EdgeFunction; 3], last_column: i64, first_row: i64) -> Self {
        let moved = edges.map(|edge| EdgeFunction { at_origin: edge.at_origin + first_row * edge.step_y, ..edge });
        Self { boundaries: moved.each_ref().map(Boundary::new), last_column }
    }

    /// Inclusive covered columns of the current row (`None` when empty), then moves down a row.
    pub fn next_row(&mut self) -> Option<(i64, i64)> {
        let (mut first, mut last) = (0, self.last_column);
        for boundary in &mut self.boundaries {
            match *boundary {
                Boundary::FirstColumn(stepper) => first = first.max(stepper.quotient),
                Boundary::LastColumn(stepper) => last = last.min(stepper.quotient),
                Boundary::Horizontal { value, .. } if value < 0 => last = -1,
                Boundary::Horizontal { .. } => {}
            }
            boundary.advance();
        }
        (first <= last).then_some((first, last))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The stepped spans must match a brute-force test of every sample.
    #[test]
    fn row_spans_match_brute_force_coverage() {
        let corners = [[37, 911], [2300, 15], [1290, 2600]];
        let origin = [128, 128];
        let edges = [
            EdgeFunction::new(corners[1], corners[2], origin),
            EdgeFunction::new(corners[2], corners[0], origin),
            EdgeFunction::new(corners[0], corners[1], origin),
        ];
        let last_column = 12;
        let first_row = 3;
        let mut spans = RowSpans::starting_at(&edges, last_column, first_row);
        for row in first_row..12 {
            let is_covered =
                |column: i64| edges.iter().all(|edge| edge.at_origin + edge.step_x * column + edge.step_y * row >= 0);
            let expected: Vec<i64> = (0..=last_column).filter(|&column| is_covered(column)).collect();
            let actual: Vec<i64> = match spans.next_row() {
                Some((first, last)) => (first..=last).collect(),
                None => Vec::new(),
            };
            assert_eq!(actual, expected, "row {row}");
        }
    }
}
