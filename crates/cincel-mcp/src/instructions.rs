//! Server instructions: fixed text so the client's prompt cache keeps hitting. The API declarations
//! live here (about 600 tokens) because every session needs them and they never change mid-session.

use cincel_script::API_DECLARATIONS;

const WORKFLOW: &str = "\
Cincel builds solid 3D models from TypeScript (or JavaScript). Workflow:
1. Block out every big part in the first `run`; declare each output with part(name, shape).
2. Read the short report: + added, ~ changed, = unchanged parts; contacts; warn lines point at script lines.
3. Fix with `run` edits (find/replace on the previous script) instead of resending the whole script.
4. Use `look` (or run's `look` option) to see the model, `measure` for exact numbers, `history` to undo or checkpoint, `export` for GLB (games) or STL.
With concept art: `reference` path → name the numbered drawings with views + one known length → measure grid cells (\"front E3:H4\") for sizes → build in the reference frame → `run` with compare: true until the fix lines are gone.
For maximum efficiency, whenever you need to perform multiple independent operations, invoke all relevant tools simultaneously rather than sequentially.
Script API:
";

pub fn instructions() -> String {
    format!("{WORKFLOW}{API_DECLARATIONS}")
}
