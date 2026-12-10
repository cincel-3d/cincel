//! The run report: a header, one line per changed part, placement and warnings. Unchanged parts are
//! counted, never listed, and a first run with many parts lists only what fits the reply budget, so
//! the reply stays short however big the scene grows.

use crate::delta::PartChange;
use crate::format::{length, point, size, volume};
use crate::history::PartState;
use crate::placement::{PairRelation, Relation};
use cincel_kernel::SolidFacts;

/// The design goal is at most 150 tokens per reply; reports tokenize at 3 or more characters per
/// token, so this many characters keeps the goal with margin.
const REPLY_BUDGET_CHARACTERS: usize = 450;
/// Room kept for the line that replaces dropped part lines.
const OMITTED_NOTE_CHARACTERS: usize = 48;

pub(crate) struct RunSummary<'a> {
    pub version: u32,
    pub milliseconds: u128,
    pub units: &'a str,
    /// Triangles of all parts together.
    pub triangles: usize,
    pub changes: Vec<PartChange<'a>>,
    pub unchanged: usize,
    pub relations: Vec<PairRelation>,
    /// Already rendered as `L<line>: message`, new warnings only.
    pub new_warnings: Vec<String>,
    pub old_warning_count: usize,
    pub checks_total: usize,
    /// Rendered as `L<line>: why`.
    pub check_failures: Vec<String>,
}

/// Over budget, the touch and gap lines go first, then part lines from the last one; the header,
/// overlaps, warnings and failed checks always stay, since they are what the agent must act on.
pub(crate) fn render(summary: &RunSummary) -> String {
    let header = header(summary);
    let mut parts: Vec<String> = summary.changes.iter().map(change_line).collect();
    let (overlaps, mut context) = relation_lines(&summary.relations);
    let alarms = alarm_lines(summary);
    let fixed = header.len() + text_length(&overlaps) + text_length(&alarms);
    let over_budget = |parts: &[String], context: &[String]| {
        fixed + text_length(parts) + text_length(context) > REPLY_BUDGET_CHARACTERS
    };
    while over_budget(&parts, &context) && context.pop().is_some() {}
    if over_budget(&parts, &context) {
        let listed = parts.len();
        while fixed + text_length(&parts) + OMITTED_NOTE_CHARACTERS > REPLY_BUDGET_CHARACTERS && parts.len() > 1 {
            parts.pop();
        }
        parts.push(format!("... {} more parts; measure them for facts", listed - parts.len()));
    }
    [vec![header], parts, overlaps, context, alarms].concat().join("\n")
}

/// Characters the lines take once joined, newlines included.
fn text_length(lines: &[String]) -> usize {
    lines.iter().map(|line| line.len() + 1).sum()
}

fn alarm_lines(summary: &RunSummary) -> Vec<String> {
    let mut lines: Vec<String> = summary.new_warnings.iter().map(|warning| format!("warn {warning}")).collect();
    if summary.checks_total > 0 {
        let passed = summary.checks_total - summary.check_failures.len();
        lines.push(format!("checks {passed}/{} ok", summary.checks_total));
        lines.extend(summary.check_failures.iter().map(|failure| format!("FAIL {failure}")));
    }
    if summary.old_warning_count > 0 {
        lines.push(format!("({} earlier warnings still apply)", summary.old_warning_count));
    }
    lines
}

fn header(summary: &RunSummary) -> String {
    let count = |predicate: fn(&PartChange) -> bool| summary.changes.iter().filter(|change| predicate(change)).count();
    let added = count(|change| matches!(change, PartChange::Added(_)));
    let changed = count(|change| matches!(change, PartChange::Changed { .. }));
    let removed = count(|change| matches!(change, PartChange::Removed(_)));
    // Zero counts are left out: they cost tokens on every reply and say nothing.
    let counts = [('+', added), ('~', changed), ('-', removed), ('=', summary.unchanged)];
    let listed: Vec<String> =
        counts.iter().filter(|(_, count)| *count > 0).map(|(sign, count)| format!("{sign}{count}")).collect();
    let tally = if listed.is_empty() { "no parts".to_owned() } else { listed.join(" ") };
    format!(
        "v{} ok {}ms {} | {tally} | {} tris",
        summary.version, summary.milliseconds, summary.units, summary.triangles
    )
}

/// A part's full facts, for `measure`.
pub(crate) fn describe(facts: &SolidFacts) -> String {
    format!("{} tris {}", brief(facts), facts.triangles)
}

/// A new part's facts in the report; its triangles count only in the header's total.
fn brief(facts: &SolidFacts) -> String {
    let mut text = format!("{} at {} vol {}", size(facts.size()), point(center(facts)), volume(facts.volume));
    if facts.genus > 0 {
        text.push_str(&format!(" holes {}", facts.genus));
    }
    if facts.bodies > 1 {
        text.push_str(&format!(" bodies {}", facts.bodies));
    }
    text
}

fn change_line(change: &PartChange) -> String {
    match change {
        PartChange::Added(part) => format!("+ {} {}", part.name, brief(&part.facts)),
        PartChange::Removed(part) => format!("- {}", part.name),
        PartChange::Changed { before, after } => format!("~ {}{}", after.name, differences(before, after)),
    }
}

/// Only the facts that moved, as `old>new`.
fn differences(before: &PartState, after: &PartState) -> String {
    let (old, new) = (&before.facts, &after.facts);
    let mut parts = Vec::new();
    let mut compare = |label: &str, old_text: String, new_text: String| {
        if old_text != new_text {
            parts.push(format!(" {label} {old_text}>{new_text}"));
        }
    };
    compare("size", size(old.size()), size(new.size()));
    compare("at", point(center(old)), point(center(new)));
    compare("vol", volume(old.volume), volume(new.volume));
    compare("holes", old.genus.to_string(), new.genus.to_string());
    compare("bodies", old.bodies.to_string(), new.bodies.to_string());
    compare("tris", old.triangles.to_string(), new.triangles.to_string());
    if before.material != after.material {
        parts.push(" material".to_string());
    }
    parts.concat()
}

fn center(facts: &SolidFacts) -> [f64; 3] {
    facts
        .bounds
        .map(|(minimum, maximum)| [0, 1, 2].map(|axis| (minimum[axis] + maximum[axis]) / 2.0))
        .unwrap_or([0.0; 3])
}

/// One line per kind of relation: the alarming `OVERLAP: a-b 84, ...` apart, then the context
/// `gap: c-d 0.07, ...` and `touch: e-f, ...`. Naming the kind once keeps large scenes short.
fn relation_lines(relations: &[PairRelation]) -> (Vec<String>, Vec<String>) {
    let overlaps = pairs_with(relations, |relation| match relation {
        Relation::Overlap { shared_volume } => Some(format!(" {}", volume(*shared_volume))),
        _ => None,
    });
    let gaps = pairs_with(relations, |relation| match relation {
        Relation::NearGap { gap } => Some(format!(" {}", length(*gap))),
        _ => None,
    });
    let touches = pairs_with(relations, |relation| matches!(relation, Relation::Touch).then(String::new));
    let line = |kind: &str, pairs: Vec<String>| (!pairs.is_empty()).then(|| format!("{kind}: {}", pairs.join(", ")));
    let alarming = line("OVERLAP", overlaps).into_iter().collect();
    let context = [line("gap", gaps), line("touch", touches)].into_iter().flatten().collect();
    (alarming, context)
}

/// `first-second` plus the measure `describe` gives, for each pair it accepts.
fn pairs_with(relations: &[PairRelation], describe: impl Fn(&Relation) -> Option<String>) -> Vec<String> {
    relations
        .iter()
        .filter_map(|pair| describe(&pair.relation).map(|measure| format!("{}-{}{measure}", pair.first, pair.second)))
        .collect()
}
