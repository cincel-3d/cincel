//! Small vector helpers shared by the camera, framing and overlay code.

pub(crate) type Vector3 = [f64; 3];

pub(crate) fn subtract(a: Vector3, b: Vector3) -> Vector3 {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

pub(crate) fn dot(a: Vector3, b: Vector3) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

pub(crate) fn scale(vector: Vector3, factor: f64) -> Vector3 {
    vector.map(|component| component * factor)
}

pub(crate) fn midpoint(a: Vector3, b: Vector3) -> Vector3 {
    [(a[0] + b[0]) * 0.5, (a[1] + b[1]) * 0.5, (a[2] + b[2]) * 0.5]
}

pub(crate) fn dot_f32(a: [f32; 3], b: [f32; 3]) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

pub(crate) fn lerp_f32(from: f32, to: f32, amount: f32) -> f32 {
    from + (to - from) * amount
}

/// Rounds half away from zero, like `f64::round`. Baseline x86-64 has no SSE4.1 rounding
/// instruction, so `f64::round` is a library call; this stays inline in the per-vertex snap.
/// Out-of-range values saturate like `as` casts.
pub(crate) fn round_to_i64(value: f64) -> i64 {
    let truncated = value as i64;
    let fraction = value - truncated as f64;
    if fraction >= 0.5 {
        truncated + 1
    } else if fraction <= -0.5 {
        truncated - 1
    } else {
        truncated
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rounding_matches_std() {
        let samples = [-2.5, -2.0, -1.75, -0.5, -0.25, 0.0, 0.25, 0.5, 1.0, 1.5, 2.49999, 1e10 + 0.5];
        for value in samples {
            assert_eq!(round_to_i64(value), value.round() as i64, "round {value}");
        }
    }
}
