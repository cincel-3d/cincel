//! Cincel's MCP server over stdio: wires the tool surface to the transport. The `cincel` binary
//! starts it with `cincel mcp`.

mod active_profile;
mod edits;
mod export_file;
mod export_paint;
mod export_plan;
mod instructions;
mod look;
mod minecraft_file;
mod minecraft_parts;
mod reference;
mod reference_setup;
mod server;
mod spec_file;
mod workspace;

use rmcp::ServiceExt;

/// Serves MCP on stdin and stdout until the client disconnects.
pub fn serve_stdio() -> Result<(), Box<dyn std::error::Error>> {
    let runtime = tokio::runtime::Builder::new_multi_thread().enable_all().build()?;
    runtime.block_on(async {
        let service = server::CincelServer::new().serve(rmcp::transport::stdio()).await?;
        service.waiting().await?;
        Ok(())
    })
}
