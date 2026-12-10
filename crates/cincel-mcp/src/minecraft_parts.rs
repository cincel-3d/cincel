//! Reads the session's parts as Minecraft elements for the active game version, and words every
//! problem as a run line that names the script line to change.

use cincel_minecraft::{BLOCK_SPACE, Element, Misfit, PartElements, Refusal, element, extract, turn_support};
use cincel_session::Session;
use std::collections::BTreeMap;

pub struct MinecraftParts {
    pub parts: Vec<PartElements>,
    pub problems: Vec<String>,
}

pub fn minecraft_parts(session: &Session, version: &str) -> Result<MinecraftParts, String> {
    let support = turn_support(version).ok_or_else(|| format!("`{version}` is not a Minecraft version"))?;
    let line = |node| session.source_line(node).map_or_else(|| "script".to_owned(), |line| format!("L{line}"));
    let mut misfits: BTreeMap<Misfit, Vec<String>> = BTreeMap::new();
    let mut problems = Vec::new();
    let mut parts = Vec::new();
    for (name, root, material) in session.part_roots() {
        let extraction = extract(session.graph(), root);
        for (node, misfit) in &extraction.misfits {
            misfits.entry(*misfit).or_default().push(line(*node));
        }
        let mut elements: Vec<Element> = Vec::new();
        for placed in &extraction.boxes {
            match element(placed, support) {
                Ok(element) => elements.push(element),
                Err(refusal) => {
                    problems.push(format!("minecraft: {}: {}", line(placed.node), refusal_text(refusal, version)))
                }
            }
        }
        if let Some(reach) = outside_block_space(&elements) {
            problems.push(format!("minecraft: `{name}` reaches {reach} px; elements must stay within -16..32 (x and y -24..24, z -16..32 in the script)"));
        }
        let color = material.base_color.map(|channel| (channel.clamp(0.0, 1.0) * 255.0).round() as u8);
        parts.push(PartElements { name, color: [color[0], color[1], color[2]], elements });
    }
    let mut lines: Vec<String> = misfits
        .into_iter()
        .map(|(misfit, mut at)| {
            at.dedup();
            format!(
                "minecraft: {} {} (models hold only boxes): {}",
                at.len(),
                misfit_text(misfit, at.len()),
                at.join(", ")
            )
        })
        .collect();
    lines.append(&mut problems);
    Ok(MinecraftParts { parts, problems: lines })
}

fn misfit_text(misfit: Misfit, count: usize) -> String {
    let plural = count != 1;
    let noun = match misfit {
        Misfit::Cylinder => "cylinder",
        Misfit::Sphere => "sphere",
        Misfit::Extrusion => "extrusion",
        Misfit::Revolution => "revolution",
        Misfit::Sweep => "sweep",
        Misfit::Loft => "loft",
        Misfit::Field => "field",
        Misfit::Smooth => "smoothed shape",
        Misfit::Blend => {
            if plural {
                return "fillets or chamfers".into();
            } else {
                "fillet or chamfer"
            }
        }
        Misfit::Shell => "shell",
        Misfit::TurnedBoolean => {
            return format!(
                "cut{} or intersection{} of boxes turned against each other",
                if plural { "s" } else { "" },
                if plural { "s" } else { "" }
            );
        }
    };
    format!("{noun}{}", if plural { "s" } else { "" })
}

fn refusal_text(refusal: Refusal, version: &str) -> String {
    match refusal {
        Refusal::Sheared => "scaled after turning, the box is slanted; scale before rotate".into(),
        Refusal::SeveralAxes => format!("turned about several axes; {version} allows one (1.21.11+ allows all three)"),
        Refusal::OffStep(angle) => format!(
            "turned {}°; {version} allows only ±22.5° and ±45° (1.21.6+ allows any angle)",
            (angle * 100.0).round() / 100.0
        ),
    }
}

/// The farthest pixel coordinate past the block space, if any element goes there.
fn outside_block_space(elements: &[Element]) -> Option<String> {
    let (low, high) = BLOCK_SPACE;
    let worst = elements
        .iter()
        .flat_map(|element| element.from.into_iter().chain(element.to))
        .filter(|value| *value < low - 1e-9 || *value > high + 1e-9)
        .max_by(|first, second| {
            let past = |value: f64| (low - value).max(value - high);
            past(*first).total_cmp(&past(*second))
        })?;
    Some(format!("{}", (worst * 100.0).round() / 100.0))
}
