//! Entry point for `limedl-mcp` (stdio MCP bridge to limedl Aria2 JSON-RPC).

use clap::Parser;
use limedl_mcp::config::Cli;
use tracing_subscriber::EnvFilter;

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    let cli = Cli::parse();

    // Always log to stderr so stdout remains pure MCP JSON-RPC framing.
    let filter = EnvFilter::try_new(&cli.log_level).unwrap_or_else(|_| EnvFilter::new("info"));
    tracing_subscriber::fmt()
        .with_env_filter(filter)
        .with_writer(std::io::stderr)
        .with_target(false)
        .init();

    limedl_mcp::run_stdio(cli.into_config()).await
}
