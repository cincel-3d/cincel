//! The `cincel` command. `cincel mcp` serves the MCP tools over stdio; `cincel <script.ts>
//! [--export out.glb|out.stl|out.step]...` runs a script once and prints the report, for humans, CI and
//! agents that drive a shell instead of MCP.

use cincel_export::{GlbOptions, write_glb, write_stl};
use cincel_kernel::Resolution;
use cincel_scene::Units;
use cincel_script::run_script;
use cincel_session::Session;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

const USAGE: &str = "usage: cincel mcp                 serve the MCP tools over stdio
       cincel <script.ts> [--export <file.glb|file.stl|file.step>]...
       cincel --version | --help";
const MCP_COMMAND: &str = "mcp";

#[derive(Debug)]
struct Arguments {
    script: PathBuf,
    exports: Vec<PathBuf>,
}

/// What the command line asks for, apart from `mcp`.
#[derive(Debug)]
enum Request {
    Help,
    Version,
    Run(Arguments),
}

fn main() -> ExitCode {
    let outcome = match std::env::args().nth(1).as_deref() {
        Some(MCP_COMMAND) => cincel_mcp::serve_stdio().map_err(|error| format!("MCP server stopped: {error}")),
        _ => run(),
    };
    match outcome {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            eprintln!("{message}");
            ExitCode::FAILURE
        }
    }
}

fn run() -> Result<(), String> {
    let arguments = match parse_arguments(std::env::args().skip(1))? {
        Request::Run(arguments) => arguments,
        Request::Help => {
            println!("{USAGE}");
            return Ok(());
        }
        Request::Version => {
            println!("cincel {}", env!("CARGO_PKG_VERSION"));
            return Ok(());
        }
    };
    let source = std::fs::read_to_string(&arguments.script)
        .map_err(|error| format!("cannot read {}: {error}", arguments.script.display()))?;
    let mut session = Session::new(Units::Millimeter, Resolution::default());
    let report = run_script(&mut session, &source).map_err(|error| error.to_string())?;
    println!("{report}");
    if arguments.exports.is_empty() {
        return Ok(());
    }
    let scene = session.scene().map_err(|error| error.to_string())?;
    for path in &arguments.exports {
        let bytes = encode(&mut session, &scene, path)?;
        std::fs::write(path, &bytes).map_err(|error| format!("cannot write {}: {error}", path.display()))?;
        println!("wrote {} ({} bytes)", path.display(), bytes.len());
    }
    Ok(())
}

fn encode(session: &mut Session, scene: &cincel_scene::Scene, path: &Path) -> Result<Vec<u8>, String> {
    let extension = path.extension().and_then(|extension| extension.to_str()).map(str::to_ascii_lowercase);
    match extension.as_deref() {
        Some("glb") => write_glb(scene, &GlbOptions::default()).map(|glb| glb.bytes).map_err(|error| error.to_string()),
        Some("stl") => write_stl(scene).map_err(|error| error.to_string()),
        Some("step" | "stp") => session.step().map(String::into_bytes).map_err(|error| error.to_string()),
        _ => Err(format!("unsupported file type `{}`; use .glb, .stl or .step", path.display())),
    }
}

fn parse_arguments(mut arguments: impl Iterator<Item = String>) -> Result<Request, String> {
    let mut script = None;
    let mut exports = Vec::new();
    while let Some(argument) = arguments.next() {
        match argument.as_str() {
            "--export" => exports.push(PathBuf::from(arguments.next().ok_or(USAGE)?)),
            "-h" | "--help" => return Ok(Request::Help),
            "-V" | "--version" => return Ok(Request::Version),
            option if option.starts_with('-') => return Err(format!("unknown option `{option}`\n{USAGE}")),
            _ if script.is_none() => script = Some(PathBuf::from(argument)),
            _ => return Err(format!("unexpected argument `{argument}`\n{USAGE}")),
        }
    }
    Ok(Request::Run(Arguments { script: script.ok_or(USAGE)?, exports }))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(line: &str) -> Result<Request, String> {
        parse_arguments(line.split_whitespace().map(String::from))
    }

    #[test]
    fn flags_and_scripts_are_told_apart() {
        assert!(matches!(parse("--version"), Ok(Request::Version)));
        assert!(matches!(parse("-h"), Ok(Request::Help)));
        assert!(parse("--frobnicate").unwrap_err().starts_with("unknown option `--frobnicate`"));
        let Ok(Request::Run(arguments)) = parse("part.ts --export a.glb --export b.step") else { panic!("not a run") };
        assert_eq!(arguments.script, PathBuf::from("part.ts"));
        assert_eq!(arguments.exports, [PathBuf::from("a.glb"), PathBuf::from("b.step")]);
        assert!(parse("").is_err());
    }
}
