//! What a Minecraft Java version lets a model element do, from the game's changelogs
//! (minecraft.wiki, "Model"): turns were one axis in 22.5° steps up to 1.21.5, one axis at any angle
//! within ±45° from 1.21.6 (25w16a), and any turn about x, y and z from 1.21.11 (25w46a).

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TurnSupport {
    /// One axis, an angle of -45, -22.5, 0, 22.5 or 45.
    SingleAxisSteps,
    /// One axis, any angle from -45 to 45.
    SingleAxis,
    /// Any angles about x, then y, then z.
    AnyAxes,
}

const ANY_ANGLE_SINCE: [u32; 3] = [1, 21, 6];
const ANY_AXES_SINCE: [u32; 3] = [1, 21, 11];
pub const ANGLE_STEP: f64 = 22.5;

/// The turn rules of a game version such as `1.21.4` or `26.1`; `None` if it is not a version.
pub fn turn_support(version: &str) -> Option<TurnSupport> {
    let numbers: Vec<u32> = version.split('.').map(str::parse).collect::<Result<_, _>>().ok()?;
    if numbers.len() < 2 {
        return None;
    }
    let at_least = |since: [u32; 3]| numbers.iter().copied().chain(std::iter::repeat(0)).take(3).ge(since);
    Some(if at_least(ANY_AXES_SINCE) {
        TurnSupport::AnyAxes
    } else if at_least(ANY_ANGLE_SINCE) {
        TurnSupport::SingleAxis
    } else {
        TurnSupport::SingleAxisSteps
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn versions_map_to_their_turn_rules() {
        assert_eq!(turn_support("1.20.1"), Some(TurnSupport::SingleAxisSteps));
        assert_eq!(turn_support("1.21.5"), Some(TurnSupport::SingleAxisSteps));
        assert_eq!(turn_support("1.21.6"), Some(TurnSupport::SingleAxis));
        assert_eq!(turn_support("1.21.10"), Some(TurnSupport::SingleAxis));
        assert_eq!(turn_support("1.21.11"), Some(TurnSupport::AnyAxes));
        assert_eq!(turn_support("26.1"), Some(TurnSupport::AnyAxes));
        assert_eq!(turn_support("latest"), None);
    }
}
