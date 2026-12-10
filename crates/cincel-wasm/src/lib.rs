//! Cincel's engine for JavaScript hosts (browsers and Node) through wasm-bindgen: a modeling
//! session whose scripts the host's own JavaScript engine executes, plus pictures and exports.
//! npm/engine wraps it in the friendlier `Cincel` class; this surface is the raw binding.

mod panic;

use cincel_kernel::Resolution;
use cincel_render::{PictureRequest, View};
use cincel_scene::{Spec, Units};
use cincel_script::HostedRun;
use cincel_session::Session;
use wasm_bindgen::prelude::*;

/// The script API in JavaScript, which the host evaluates before each script.
#[wasm_bindgen]
pub fn prelude() -> String {
    cincel_script::PRELUDE.to_string()
}

/// Lazily loaded namespaces as JSON: `{"field": [[source, file], ...], "lib": [...]}`.
#[wasm_bindgen]
pub fn libraries() -> String {
    let entries: serde_json::Map<String, serde_json::Value> =
        cincel_script::LIBRARIES.iter().map(|(name, sources)| (name.to_string(), serde_json::json!(sources))).collect();
    serde_json::Value::Object(entries).to_string()
}

/// The script API as TypeScript declarations, for editors and agents.
#[wasm_bindgen(js_name = apiDeclarations)]
pub fn api_declarations() -> String {
    cincel_script::API_DECLARATIONS.to_string()
}

#[wasm_bindgen(getter_with_clone)]
pub struct Picture {
    pub png: Vec<u8>,
    /// Image size and each view's scale, such as "768x768 px | FRONT -Y 0.130mm/px, ...".
    pub caption: String,
}

#[wasm_bindgen]
pub struct Engine {
    session: Session,
    run: Option<HostedRun>,
}

#[wasm_bindgen]
impl Engine {
    /// A new session in `units`: "mm", "cm", "m" or "in".
    #[wasm_bindgen(constructor)]
    pub fn new(units: &str) -> Result<Engine, JsError> {
        let units = Units::parse(units)
            .ok_or_else(|| JsError::new(&format!("unknown units `{units}`; use mm, cm, m or in")))?;
        Ok(Engine { session: Session::new(units, Resolution::default()), run: None })
    }

    /// Starts a run: returns the script with its types stripped, for the host to execute after the
    /// prelude, under the file name `script.ts`. Every run must end with `finishRun`.
    #[wasm_bindgen(js_name = beginRun)]
    pub fn begin_run(&mut self, source: &str) -> Result<String, JsError> {
        if self.run.is_some() {
            return Err(JsError::new("a script run is already in progress; end it with finishRun"));
        }
        let run = HostedRun::start(&mut self.session, source, &Spec::new())
            .map_err(|error| JsError::new(&error.to_string()))?;
        let javascript = run.javascript().to_string();
        self.run = Some(run);
        Ok(javascript)
    }

    /// The value of `__specJson` for the current run.
    #[wasm_bindgen(js_name = specJson)]
    pub fn spec_json(&self) -> Result<String, JsError> {
        Ok(self.active_run()?.spec_json().to_string())
    }

    /// `__host`: records one call made on `line` of the script; returns the new shape's handle.
    pub fn record(&self, json: &str, line: u32) -> Result<u32, JsError> {
        self.active_run()?.recording().record(json, line).map_err(|message| JsError::new(&message))
    }

    /// `__print`.
    pub fn print(&self, text: String) -> Result<(), JsError> {
        self.active_run()?.recording().print(text);
        Ok(())
    }

    /// Ends the run. `error` is the message of an exception the script threw, `line` its line in
    /// `script.ts` when the stack showed one. Returns the report; throws the script's error.
    #[wasm_bindgen(js_name = finishRun)]
    pub fn finish_run(&mut self, error: Option<String>, line: Option<u32>) -> Result<String, JsError> {
        let run = self.run.take().ok_or_else(|| JsError::new("no script run is in progress"))?;
        let outcome = match error {
            Some(message) => Err(run.thrown(&message, line)),
            None => Ok(()),
        };
        run.finish(&mut self.session, outcome).map_err(|error| JsError::new(&error.to_string()))
    }

    pub fn undo(&mut self) -> Result<String, JsError> {
        self.idle()?;
        self.session.undo().map_err(session_error)
    }

    pub fn checkpoint(&mut self, label: &str) -> Result<String, JsError> {
        self.idle()?;
        self.session.checkpoint(label).map_err(session_error)
    }

    pub fn history(&self) -> String {
        self.session.history_text()
    }

    /// One part's size, or the distance and clearance between two parts.
    pub fn measure(&mut self, first: &str, second: Option<String>) -> Result<String, JsError> {
        self.idle()?;
        self.session.measure(first, second.as_deref()).map_err(session_error)
    }

    /// Views among front, back, left, right, top, bottom and iso (empty: front, right, top, iso)
    /// tiled into one PNG; `size` is pixels per view (128–1024, default 384).
    pub fn look(
        &mut self,
        views: Vec<String>,
        size: Option<u32>,
        highlight: Option<String>,
        labels: bool,
    ) -> Result<Picture, JsError> {
        let views = views
            .iter()
            .map(|name| name.parse::<View>())
            .collect::<Result<Vec<_>, _>>()
            .map_err(|message| JsError::new(&message))?;
        let scene = self.scene()?;
        let picture = cincel_render::picture(&scene, &PictureRequest { views, size, highlight, labels })
            .map_err(|message| JsError::new(&message))?;
        Ok(Picture { png: picture.png, caption: picture.caption })
    }

    /// Binary glTF: Y up, meters, one node per part with its material.
    #[wasm_bindgen(js_name = exportGlb)]
    pub fn export_glb(&mut self) -> Result<Vec<u8>, JsError> {
        let scene = self.scene()?;
        cincel_export::write_glb(&scene, &cincel_export::GlbOptions::default())
            .map(|glb| glb.bytes)
            .map_err(|error| JsError::new(&error.to_string()))
    }

    /// Binary STL of all parts, in the session's units, Z up.
    #[wasm_bindgen(js_name = exportStl)]
    pub fn export_stl(&mut self) -> Result<Vec<u8>, JsError> {
        let scene = self.scene()?;
        cincel_export::write_stl(&scene).map_err(|error| JsError::new(&error.to_string()))
    }

    /// STEP with exact surfaces, for CAD programs.
    #[wasm_bindgen(js_name = exportStep)]
    pub fn export_step(&mut self) -> Result<String, JsError> {
        self.idle()?;
        self.session.step().map_err(session_error)
    }
}

impl Engine {
    fn active_run(&self) -> Result<&HostedRun, JsError> {
        self.run.as_ref().ok_or_else(|| JsError::new("no script run is in progress; start one with beginRun"))
    }

    /// The session's graph is lent to a run in progress, so nothing else may touch it meanwhile.
    fn idle(&self) -> Result<(), JsError> {
        match self.run {
            Some(_) => Err(JsError::new("a script run is in progress; end it with finishRun first")),
            None => Ok(()),
        }
    }

    fn scene(&mut self) -> Result<cincel_scene::Scene, JsError> {
        self.idle()?;
        self.session.scene().map_err(session_error)
    }
}

fn session_error(error: cincel_session::SessionError) -> JsError {
    JsError::new(&error.to_string())
}
