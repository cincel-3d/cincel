//! "Did you mean" hints for unknown names, the most common slip when an agent guesses the API.

/// Script-visible API, kept in sync with prelude.js.
const API_NAMES: [&str; 19] = [
    "box",
    "cylinder",
    "cone",
    "sphere",
    "extrude",
    "revolve",
    "fuse",
    "part",
    "print",
    "move",
    "rotate",
    "scale",
    "mirror",
    "cut",
    "intersect",
    "expect",
    "spec",
    "Math",
    "JSON",
];
/// Names further than this many edits from every API name get no suggestion.
const MAX_EDIT_DISTANCE: usize = 3;

pub(crate) fn suggestion_for(message: &str) -> Option<String> {
    let unknown = unknown_name(message)?;
    let (best, distance) =
        API_NAMES.iter().map(|name| (*name, edit_distance(&unknown, name))).min_by_key(|(_, distance)| *distance)?;
    (distance <= MAX_EDIT_DISTANCE && distance > 0).then(|| format!("did you mean `{best}`?"))
}

/// `'boxx' is not defined` and `not a function` messages carry the offending name.
fn unknown_name(message: &str) -> Option<String> {
    if let Some(rest) = message.strip_suffix(" is not defined") {
        return Some(rest.trim_matches('\'').to_string());
    }
    let rest = message.strip_suffix(" is not a function")?;
    Some(rest.rsplit('.').next()?.trim_matches('\'').to_string())
}

fn edit_distance(first: &str, second: &str) -> usize {
    let second: Vec<char> = second.chars().collect();
    let mut previous: Vec<usize> = (0..=second.len()).collect();
    for (row, first_char) in first.chars().enumerate() {
        let mut current = vec![row + 1];
        for (column, second_char) in second.iter().enumerate() {
            let substitution = previous[column] + usize::from(first_char != *second_char);
            current.push(substitution.min(previous[column + 1] + 1).min(current[column] + 1));
        }
        previous = current;
    }
    previous[second.len()]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn suggests_the_closest_api_name() {
        assert_eq!(suggestion_for("'cylindre' is not defined").as_deref(), Some("did you mean `cylinder`?"));
        assert_eq!(suggestion_for("not a function"), None);
    }
}
