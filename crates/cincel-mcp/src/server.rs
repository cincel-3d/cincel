//! The MCP tool surface. Few, stable tools (the client caches their definitions); each answer is a
//! short text report. Kernel work runs on a blocking thread so the protocol loop stays responsive.

use crate::edits::ScriptEdit;
use crate::export_file::{BodyChoice, CollisionChoice};
use crate::export_paint::PaintKind;
use crate::export_plan::ExportChoices;
use crate::instructions::instructions;
use crate::look::LookOptions;
use crate::reference::Answer;
use crate::workspace::{HistoryAction, Workspace};
use base64::Engine;
use cincel_scene::BodyMotion;
use cincel_session::ColliderKind;
use rmcp::handler::server::{router::tool::ToolRouter, wrapper::Parameters};
use rmcp::model::{CallToolResult, ContentBlock, Implementation, ServerCapabilities, ServerConfig};
use rmcp::{ErrorData, ServerHandler, tool, tool_handler, tool_router};
use serde::Deserialize;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct RunRequest {
    /// Full TypeScript/JavaScript script. Omit when sending `edits`.
    pub script: Option<String>,
    /// Find/replace edits applied to the last script that ran.
    #[serde(default)]
    pub edits: Vec<ScriptEdit>,
    /// Also return a picture of the result (same options as `look`), saving a separate call.
    pub look: Option<LookOptions>,
    /// Also compare the result against the calibrated reference art (report + overlay picture).
    #[serde(default)]
    pub compare: bool,
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct ReferenceRequest {
    /// Open concept art (PNG/JPEG/WebP); answers with its drawings numbered.
    pub path: Option<String>,
    /// Name each drawing in reading order: front, back, left, right, top, bottom or skip.
    #[serde(default)]
    pub views: Vec<String>,
    /// One real length: "<view> <axis> <length>", e.g. "front x 120". Calibrates every view.
    pub known: Option<String>,
    /// Read sizes off the art: "front E3:H4", "right B1", or "top" for the whole view.
    #[serde(default)]
    pub measure: Vec<String>,
    /// Where each part shows, per view: region numbers from the grid picture ({"roof": "front 3, right 3"}),
    /// or cells for the AI segmenter when regions merge parts: a cell on it, a box, "-" a cell to leave out
    /// ({"blade": "front E3:H4 -F4"}).
    /// Saved with the art; an empty value removes the part.
    #[serde(default)]
    pub parts: std::collections::BTreeMap<String, String>,
    /// Compare the current model against the art.
    #[serde(default)]
    pub compare: bool,
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct MeasureRequest {
    /// Part to measure.
    pub part: String,
    /// Second part: reports contact, gap and per-axis offsets between the two.
    pub other: Option<String>,
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "lowercase")]
pub enum HistoryKind {
    List,
    Undo,
    Checkout,
    Checkpoint,
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct HistoryRequest {
    pub action: HistoryKind,
    /// checkout: version (`v3`) or checkpoint label; checkpoint: label to save.
    pub target: Option<String>,
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct ExportRequest {
    /// Output file: `.glb` (Y-up meters) or `.stl` (mm); Minecraft profiles `.json`, `.geo.json`, `.bbmodel`.
    /// `{part}` in an `.stl` path writes one file per part, e.g. `parts/{part}.stl`.
    pub path: String,
    /// GLB color: `flat` part colors (default); `palette` one material and a tiny palette texture;
    /// `art` the reference art projected into a texture; `vertex` the art as vertex colors.
    pub paint: Option<PaintKind>,
    /// Texture side in pixels for `art` (power of two); default follows the art's resolution.
    pub resolution: Option<u32>,
    /// GLB levels of detail as shares of each part's triangles, e.g. `[0.5, 0.25]`; linked with
    /// MSFT_lod (Babylon.js, UnityGLTF; other loaders show the full mesh).
    pub lods: Option<Vec<f32>>,
    /// GLB colliders (OMI_physics_body, imported by Godot): `pieces` exact boxes, spheres and
    /// cylinders from the model plus convex hulls; `hull` one convex hull per part; `mesh` the
    /// part's own triangles (static only).
    pub collision: Option<CollisionChoice>,
    /// Body motion for colliders: `static` (default), `kinematic` or `dynamic`.
    pub body: Option<BodyChoice>,
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct ProfileRequest {
    /// Target to switch to: general, roblox, unity, godot, impresion-3d or minecraft-java-<version>
    /// (e.g. minecraft-java-1.21.4). Omit to see the active one.
    pub name: Option<String>,
}

#[derive(Clone)]
pub struct CincelServer {
    workspace: Arc<Mutex<Workspace>>,
    #[expect(dead_code, reason = "read by the tool_handler macro")]
    tool_router: ToolRouter<Self>,
}

impl CincelServer {
    pub fn new() -> Self {
        let folder = std::env::current_dir().unwrap_or_default();
        Self { workspace: Arc::new(Mutex::new(Workspace::new(folder))), tool_router: Self::tool_router() }
    }

    async fn with_workspace<F>(&self, work: F) -> Result<CallToolResult, ErrorData>
    where
        F: FnOnce(&mut Workspace) -> Result<String, String> + Send + 'static,
    {
        self.with_workspace_blocks(move |workspace| work(workspace).map(|text| vec![ContentBlock::text(text)])).await
    }

    async fn with_workspace_blocks<F>(&self, work: F) -> Result<CallToolResult, ErrorData>
    where
        F: FnOnce(&mut Workspace) -> Result<Vec<ContentBlock>, String> + Send + 'static,
    {
        let workspace = self.workspace.clone();
        let outcome = tokio::task::spawn_blocking(move || {
            let mut workspace = workspace.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
            let mut blocks = work(&mut workspace)?;
            // The profile's briefing rides on the first successful reply, once.
            blocks.extend(workspace.profile.take_briefing().map(ContentBlock::text));
            Ok::<_, String>(blocks)
        })
        .await
        .map_err(|error| ErrorData::internal_error(format!("tool task failed: {error}"), None))?;
        Ok(match outcome {
            Ok(blocks) => CallToolResult::success(blocks),
            Err(text) => CallToolResult::error(vec![ContentBlock::text(text)]),
        })
    }
}

#[tool_router]
impl CincelServer {
    #[tool(description = "Run a modeling script (or edits to the last one) and get a short delta report.")]
    async fn run(&self, Parameters(request): Parameters<RunRequest>) -> Result<CallToolResult, ErrorData> {
        self.with_workspace_blocks(move |workspace| {
            let report = workspace.run(request.script, &request.edits)?;
            let mut blocks = vec![ContentBlock::text(report)];
            if let Some(options) = &request.look {
                blocks.extend(picture_blocks(workspace, options)?);
            }
            if request.compare {
                blocks.extend(answer_blocks(workspace.compare()?));
            }
            Ok(blocks)
        })
        .await
    }

    #[tool(description = "Picture of the model: several orthographic views tiled in one PNG, with mm per pixel.")]
    async fn look(&self, Parameters(options): Parameters<LookOptions>) -> Result<CallToolResult, ErrorData> {
        self.with_workspace_blocks(move |workspace| picture_blocks(workspace, &options)).await
    }

    #[tool(
        description = "Reference art: open it, name its views with one known length, measure grid cells, compare the model."
    )]
    async fn reference(&self, Parameters(request): Parameters<ReferenceRequest>) -> Result<CallToolResult, ErrorData> {
        self.with_workspace_blocks(move |workspace| {
            let mut blocks = Vec::new();
            if let Some(path) = &request.path {
                let opened = workspace.reference.open(&PathBuf::from(path))?;
                if request.views.is_empty() {
                    blocks.extend(answer_blocks(opened));
                }
            }
            match (request.views.is_empty(), &request.known) {
                (false, Some(known)) => {
                    blocks.extend(answer_blocks(workspace.reference.calibrate(&request.views, known)?))
                }
                (false, None) => return Err("views need `known`: one real length such as \"front x 120\"".into()),
                (true, Some(_)) => return Err("`known` needs `views`: name every drawing first".into()),
                (true, None) => {}
            }
            if !request.parts.is_empty() {
                blocks.push(ContentBlock::text(workspace.reference.assign(&request.parts)?));
            }
            if !request.measure.is_empty() {
                blocks.push(ContentBlock::text(workspace.reference.measure(&request.measure)?));
            }
            if request.compare {
                blocks.extend(answer_blocks(workspace.compare()?));
            }
            if blocks.is_empty() {
                return Err("nothing asked: give path, views + known, parts, measure or compare".into());
            }
            Ok(blocks)
        })
        .await
    }

    #[tool(description = "Exact facts of one part, or how two parts sit relative to each other.")]
    async fn measure(&self, Parameters(request): Parameters<MeasureRequest>) -> Result<CallToolResult, ErrorData> {
        self.with_workspace(move |workspace| workspace.measure(&request.part, request.other.as_deref())).await
    }

    #[tool(description = "List versions, undo, checkout a version or label, or save a checkpoint label.")]
    async fn history(&self, Parameters(request): Parameters<HistoryRequest>) -> Result<CallToolResult, ErrorData> {
        self.with_workspace(move |workspace| {
            let target = request.target.as_deref();
            let needs_target = || target.ok_or_else(|| "this action needs `target`".to_string());
            let action = match request.action {
                HistoryKind::List => HistoryAction::List,
                HistoryKind::Undo => HistoryAction::Undo,
                HistoryKind::Checkout => HistoryAction::Checkout(needs_target()?),
                HistoryKind::Checkpoint => HistoryAction::Checkpoint(needs_target()?),
            };
            workspace.history(action)
        })
        .await
    }

    #[tool(description = "Write the current model to a file; the active profile sets units, origin and limits.")]
    async fn export(&self, Parameters(request): Parameters<ExportRequest>) -> Result<CallToolResult, ErrorData> {
        let choices = ExportChoices {
            paint: request.paint.unwrap_or(PaintKind::Flat),
            resolution: request.resolution,
            lod_ratios: request.lods,
            collision: request
                .collision
                .map(|kind| (collider_kind(kind), body_motion(request.body.unwrap_or(BodyChoice::Static)))),
        };
        self.with_workspace(move |workspace| workspace.export(&PathBuf::from(request.path), choices)).await
    }

    #[tool(
        description = "Target profile (Roblox, Godot, Unity, 3D printing, Minecraft): show it or switch and save it."
    )]
    async fn profile(&self, Parameters(request): Parameters<ProfileRequest>) -> Result<CallToolResult, ErrorData> {
        self.with_workspace(move |workspace| match &request.name {
            Some(name) => workspace.switch_profile(name),
            None => Ok(workspace.profile.describe()),
        })
        .await
    }
}

fn collider_kind(choice: CollisionChoice) -> ColliderKind {
    match choice {
        CollisionChoice::Pieces => ColliderKind::Pieces,
        CollisionChoice::Hull => ColliderKind::Hull,
        CollisionChoice::Mesh => ColliderKind::Mesh,
    }
}

fn body_motion(choice: BodyChoice) -> BodyMotion {
    match choice {
        BodyChoice::Static => BodyMotion::Static,
        BodyChoice::Kinematic => BodyMotion::Kinematic,
        BodyChoice::Dynamic => BodyMotion::Dynamic,
    }
}

fn answer_blocks((text, png): Answer) -> Vec<ContentBlock> {
    let mut blocks = vec![ContentBlock::text(text)];
    if let Some(png) = png {
        blocks.insert(0, ContentBlock::image(base64::engine::general_purpose::STANDARD.encode(&png), "image/png"));
    }
    blocks
}

fn picture_blocks(workspace: &mut Workspace, options: &LookOptions) -> Result<Vec<ContentBlock>, String> {
    let picture = workspace.look(options)?;
    let encoded = base64::engine::general_purpose::STANDARD.encode(&picture.png);
    Ok(vec![ContentBlock::image(encoded, "image/png"), ContentBlock::text(picture.caption)])
}

#[tool_handler]
impl ServerHandler for CincelServer {
    fn get_info(&self) -> ServerConfig {
        let mut identity = Implementation::new("cincel", env!("CARGO_PKG_VERSION"));
        identity.title = Some("Cincel".into());
        ServerConfig::new(ServerCapabilities::builder().enable_tools().build())
            .with_server_info(identity)
            .with_instructions(instructions())
    }
}
