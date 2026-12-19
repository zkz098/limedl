//! Standalone MCP server bridging AI agents to `limedl` via Aria2 JSON-RPC.

pub mod config;
pub mod models;
pub mod rpc_client;
pub mod security;
pub mod server;

use anyhow::Result;
use rmcp::ServiceExt;

use crate::config::Config;
use crate::server::LimedlMcpServer;

/// Start the MCP server on stdio using the supplied configuration.
pub async fn run_stdio(config: Config) -> Result<()> {
    let server = LimedlMcpServer::from_config(config)?;
    let service = server.serve(rmcp::transport::stdio()).await?;
    service.waiting().await?;
    Ok(())
}
