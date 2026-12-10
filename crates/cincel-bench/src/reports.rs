//! Token goal: every engine reply without an image stays at or under 150 tokens. Characters are
//! exact; tokens here are an estimate (CHARACTERS_PER_TOKEN); the AI runner records exact usage.

use crate::corpus::{EDITS, SCRIPTS, edited};
use cincel_kernel::Resolution;
use cincel_scene::Units;
use cincel_script::run_script;
use cincel_session::Session;

/// Compact reports are dense with digits and symbols, which tokenize short; 3 is conservative.
pub const CHARACTERS_PER_TOKEN: f64 = 3.0;

pub struct ReplySize {
    pub name: String,
    pub characters: usize,
    pub estimated_tokens: usize,
}

fn size(name: String, reply: &str) -> ReplySize {
    let characters = reply.chars().count();
    ReplySize { name, characters, estimated_tokens: (characters as f64 / CHARACTERS_PER_TOKEN).ceil() as usize }
}

fn session() -> Session {
    Session::new(Units::Millimeter, Resolution::default())
}

/// The reply to each corpus script's first run, and to each corpus edit run after its script.
pub fn measure() -> Vec<ReplySize> {
    let mut sizes = Vec::new();
    for (name, script) in SCRIPTS {
        let reply = run_script(&mut session(), script).expect("corpus script runs");
        sizes.push(size(format!("first run: {name}"), &reply));
    }
    for edit in EDITS {
        let mut warm = session();
        run_script(&mut warm, edit.script).expect("corpus script runs");
        let reply = run_script(&mut warm, &edited(edit)).expect("corpus edit runs");
        sizes.push(size(format!("edit: {}", edit.name), &reply));
    }
    sizes
}
