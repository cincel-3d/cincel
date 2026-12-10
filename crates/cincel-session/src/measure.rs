//! On-demand measurements: one part's facts, or how two parts sit relative to each other.

use crate::format::{length, point, volume};
use crate::report::describe;
use cincel_kernel::{Contact, KernelError, Solid, contact_between};

const AXES: [&str; 3] = ["x", "y", "z"];

pub(crate) fn part(name: &str, solid: &Solid) -> String {
    let facts = solid.facts();
    let bounds = facts
        .bounds
        .map(|(minimum, maximum)| format!(" min {} max {}", point(minimum), point(maximum)))
        .unwrap_or_default();
    format!("{name} {} area {}{bounds}", describe(&facts), volume(facts.surface_area))
}

pub(crate) fn between(
    first_name: &str,
    first: &Solid,
    second_name: &str,
    second: &Solid,
) -> Result<String, KernelError> {
    let contact = match contact_between(first, second)? {
        Contact::Overlapping { shared_volume } => format!("overlap {}", volume(shared_volume)),
        Contact::Touching => "touch".to_string(),
        Contact::Separate { gap } => format!("gap {}", length(gap)),
        Contact::Far { at_least } => format!("gap >{}", length(at_least)),
    };
    let (Some(first_bounds), Some(second_bounds)) = (first.bounds(), second.bounds()) else {
        return Ok(format!("{first_name}-{second_name} {contact} (one part is empty)"));
    };
    let axes: Vec<String> = (0..3).map(|axis| axis_relation(axis, first_bounds, second_bounds)).collect();
    Ok(format!("{first_name}-{second_name} {contact} | {second_name} vs {first_name}: {}", axes.join(" ")))
}

/// `z +5` means the second part starts 5 above the first's top; `x ov 10` means 10 of overlap.
fn axis_relation(axis: usize, first: ([f64; 3], [f64; 3]), second: ([f64; 3], [f64; 3])) -> String {
    let above = second.0[axis] - first.1[axis];
    let below = first.0[axis] - second.1[axis];
    let label = AXES[axis];
    let signed = |sign: &str, distance: f64| match length(distance).as_str() {
        "0" => format!("{label} 0"),
        text => format!("{label} {sign}{text}"),
    };
    if above >= 0.0 {
        return signed("+", above);
    }
    if below >= 0.0 {
        return signed("-", below);
    }
    let overlap = first.1[axis].min(second.1[axis]) - first.0[axis].max(second.0[axis]);
    format!("{label} ov {}", length(overlap))
}
