//! CLI and environment configuration for `limedl-mcp`.

use std::path::PathBuf;

use clap::Parser;

/// Standalone MCP server that bridges AI agents to a running `limedl` instance
/// over its Aria2-compatible JSON-RPC endpoint.
#[derive(Debug, Clone, Parser)]
#[command(name = "limedl-mcp", version, about)]
pub struct Cli {
    /// Aria2 JSON-RPC endpoint URL of the running limedl-native or limedl-server instance.
    #[arg(
        long,
        env = "LIMEDL_RPC_URL",
        default_value = "http://127.0.0.1:6800/jsonrpc"
    )]
    pub rpc_url: String,

    /// Shared or per-client RPC secret token (passed as `token:<secret>`).
    #[arg(long, env = "LIMEDL_RPC_SECRET")]
    pub rpc_secret: Option<String>,

    /// Optional base download directory that confines `subdir` requests from `add_download`.
    /// When omitted, `add_download` rejects custom subdirectories and lets limedl use its
    /// configured default download directory.
    #[arg(long, env = "LIMEDL_MCP_DOWNLOAD_ROOT")]
    pub download_root: Option<PathBuf>,

    /// Log level written to stderr (`trace`, `debug`, `info`, `warn`, `error`).
    #[arg(long, env = "LIMEDL_MCP_LOG_LEVEL", default_value = "info")]
    pub log_level: String,

    /// HTTP timeout in seconds for each JSON-RPC request.
    #[arg(long, env = "LIMEDL_MCP_TIMEOUT_SECS", default_value_t = 15)]
    pub timeout_secs: u64,
}

impl Cli {
    pub fn into_config(self) -> Config {
        Config {
            rpc_url: self.rpc_url,
            rpc_secret: self.rpc_secret.filter(|s| !s.is_empty()),
            download_root: self.download_root,
            timeout_secs: self.timeout_secs.clamp(1, 120),
        }
    }
}

/// Runtime configuration derived from [`Cli`].
#[derive(Debug, Clone)]
pub struct Config {
    pub rpc_url: String,
    pub rpc_secret: Option<String>,
    pub download_root: Option<PathBuf>,
    pub timeout_secs: u64,
}
