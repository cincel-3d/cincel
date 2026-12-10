//! Applies find/replace edits to the previous script, so a small change costs a few output tokens
//! instead of rewriting the whole script (writing is the slowest part of an agent's turn).

use serde::Deserialize;

#[derive(Debug, Clone, Deserialize, schemars::JsonSchema)]
pub struct ScriptEdit {
    /// Exact text to find in the previous script; must occur exactly once.
    pub find: String,
    pub replace: String,
}

pub fn apply_edits(previous: &str, edits: &[ScriptEdit]) -> Result<String, String> {
    let mut script = previous.to_string();
    for (index, edit) in edits.iter().enumerate() {
        let occurrences = script.matches(&edit.find).count();
        if occurrences != 1 {
            let found = if occurrences == 0 { "not found".to_string() } else { format!("found {occurrences} times") };
            return Err(format!("edit {}: `find` text {found}; it must match exactly once", index + 1));
        }
        script = script.replacen(&edit.find, &edit.replace, 1);
    }
    Ok(script)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn edit(find: &str, replace: &str) -> ScriptEdit {
        ScriptEdit { find: find.into(), replace: replace.into() }
    }

    #[test]
    fn edits_apply_in_order() {
        let result = apply_edits("box(1)\nbox(2)", &[edit("box(1)", "box(3)"), edit("box(3)", "box(4)")]).unwrap();
        assert_eq!(result, "box(4)\nbox(2)");
    }

    #[test]
    fn ambiguous_edits_are_rejected() {
        assert!(apply_edits("a a", &[edit("a", "b")]).unwrap_err().contains("2 times"));
    }
}
