//! `cincel-bench engine [--thingi <dir>] [--out <file.json>]` measures the engine against the design
//! goals; `cincel-bench grade <reference> <answer>` grades one AI answer (STL file or folder);
//! `cincel-bench export <script.ts> <out.stl|out.glb>` turns a task's reference script into its
//! reference STL (`{part}` in the path: one file per part), or a colored GLB for the concept art.

mod boolean_check;
mod booleans;
mod check;
mod corpus;
mod determinism;
mod grade;
mod latency;
mod mesh;
mod random;
mod reports;
mod thingi;

use serde_json::json;
use std::path::PathBuf;
use std::process::ExitCode;

const USAGE: &str = "usage: cincel-bench engine [--thingi <dir>] [--out <file.json>]\n       cincel-bench grade <reference.stl|dir> <answer.stl|dir>\n       cincel-bench export <script.ts> <out.stl|out.glb>";

fn main() -> ExitCode {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    let outcome = match arguments.first().map(String::as_str) {
        Some("engine") => engine(&arguments[1..]),
        Some("grade") => grade_command(&arguments[1..]),
        Some("export") => export_command(&arguments[1..]),
        _ => Err(USAGE.to_string()),
    };
    match outcome {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            eprintln!("{message}");
            ExitCode::FAILURE
        }
    }
}

fn grade_command(arguments: &[String]) -> Result<(), String> {
    let [reference, answer] = arguments else { return Err(USAGE.to_string()) };
    let result = grade::grade(&PathBuf::from(reference), &PathBuf::from(answer))?;
    println!("{result}");
    Ok(())
}

/// Stands for each part's name in an output path that asks for one STL per part.
const PART_PLACEHOLDER: &str = "{part}";

/// Runs a script in a fresh millimeter session and writes its parts into one STL (mm), one STL
/// per part, or one GLB.
fn export_command(arguments: &[String]) -> Result<(), String> {
    let [script, out] = arguments else { return Err(USAGE.to_string()) };
    let source = std::fs::read_to_string(script).map_err(|error| format!("cannot read {script}: {error}"))?;
    let mut session =
        cincel_session::Session::new(cincel_scene::Units::Millimeter, cincel_kernel::Resolution::default());
    let report =
        cincel_script::run_script(&mut session, &source).map_err(|error| format!("{script} failed: {error}"))?;
    let scene = session.scene().map_err(|error| format!("{script} has no scene: {error}"))?;
    let files: Vec<(String, cincel_scene::Scene)> = if out.contains(PART_PLACEHOLDER) {
        let single = |part: &cincel_scene::Part| cincel_scene::Scene { units: scene.units, parts: vec![part.clone()] };
        scene.parts.iter().map(|part| (out.replace(PART_PLACEHOLDER, &part.name), single(part))).collect()
    } else {
        vec![(out.clone(), scene)]
    };
    for (file, scene) in files {
        let bytes = if file.ends_with(".glb") {
            cincel_export::write_glb(&scene, &cincel_export::GlbOptions::default()).map(|glb| glb.bytes)
        } else {
            cincel_export::write_stl(&scene)
        };
        let bytes = bytes.map_err(|error| format!("cannot export {script}: {error}"))?;
        if let Some(parent) = std::path::Path::new(&file).parent() {
            std::fs::create_dir_all(parent).map_err(|error| format!("cannot create {}: {error}", parent.display()))?;
        }
        std::fs::write(&file, bytes).map_err(|error| format!("cannot write {file}: {error}"))?;
    }
    println!("{report}");
    Ok(())
}

fn flag(arguments: &[String], name: &str) -> Result<Option<PathBuf>, String> {
    match arguments.iter().position(|argument| argument == name) {
        None => Ok(None),
        Some(index) => arguments
            .get(index + 1)
            .map(|value| Some(PathBuf::from(value)))
            .ok_or(format!("{name} needs a path\n{USAGE}")),
    }
}

fn engine(arguments: &[String]) -> Result<(), String> {
    let thingi_dir = flag(arguments, "--thingi")?;
    let out = flag(arguments, "--out")?;
    let families = booleans::run();
    let thingi = thingi_dir.map(|directory| thingi::run(&directory)).transpose()?;
    let edits = latency::edit_ms();
    let replies = reports::measure();
    let fingerprints = determinism::measure();
    let result = json!({
        "booleans": {
            "pairs_per_family": booleans::PAIRS_PER_FAMILY,
            "aligned_boxes": families.aligned.to_json(),
            "rotated_boxes": families.rotated.to_json(),
            "curved": families.curved.to_json(),
            "touching_boxes": families.touching.to_json(),
        },
        "thingi10k": thingi.as_ref().map(|result| json!({
            "models": result.models,
            "refused": result.refused,
            "booleans": result.tally.to_json(),
        })),
        "latency_ms": {
            "first_run_turret": latency::first_run_ms(),
            "edits": edits.iter().map(|(name, ms)| json!({ "edit": name, "ms": ms })).collect::<Vec<_>>(),
            "preview_512": latency::preview_ms(),
        },
        "replies": {
            "characters_per_token": reports::CHARACTERS_PER_TOKEN,
            "sizes": replies.iter().map(|reply| json!({ "reply": reply.name, "characters": reply.characters, "estimated_tokens": reply.estimated_tokens })).collect::<Vec<_>>(),
        },
        "determinism": fingerprints.iter().map(|print| json!({ "script": print.name, "repeatable": print.is_repeatable, "glb_sha256": print.glb_sha256, "stl_sha256": print.stl_sha256 })).collect::<Vec<_>>(),
    });
    let text = serde_json::to_string_pretty(&result).expect("JSON values serialize");
    match out {
        Some(path) => {
            std::fs::write(&path, text).map_err(|error| format!("cannot write {}: {error}", path.display()))?
        }
        None => println!("{text}"),
    }
    Ok(())
}
