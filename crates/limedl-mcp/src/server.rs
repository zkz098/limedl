//! MCP server exposing safe, agent-friendly limedl download tools over stdio.

use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use rmcp::handler::server::router::tool::ToolRouter;
use rmcp::handler::server::wrapper::Parameters;
use rmcp::model::{CallToolResult, ContentBlock, ServerCapabilities, ServerConfig};
use rmcp::schemars::{self, JsonSchema};
use rmcp::{ErrorData, ServerHandler, tool, tool_handler, tool_router};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::config::Config;
use crate::models::{DownloadSummaryView, GlobalStatView};
use crate::rpc_client::{Aria2RpcClient, RpcClientError};
use crate::security::{
    ValidationError, resolve_safe_dir, validate_download_url, validate_file_name, validate_gid,
};

#[derive(Debug, Deserialize, JsonSchema)]
pub struct AddDownloadParams {
    /// Primary download URL (http, https, or magnet).
    pub url: String,
    /// Optional mirror URLs for HTTP(S) downloads.
    #[serde(default)]
    pub mirror_urls: Option<Vec<String>>,
    /// Optional relative subdirectory inside the server's configured --download-root.
    /// Rejected if --download-root is unset or if the path escapes the root.
    #[serde(default)]
    pub subdir: Option<String>,
    /// Optional output file name (must not contain path separators).
    #[serde(default)]
    pub file_name: Option<String>,
    /// Optional maximum retry count (0..=20).
    #[serde(default)]
    pub max_retries: Option<u32>,
    /// Optional custom User-Agent header for HTTP(S) downloads.
    #[serde(default)]
    pub user_agent: Option<String>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct ListDownloadsParams {
    /// Filter by queue state: `all`, `active`, `waiting`, or `stopped`. Defaults to `all`.
    #[serde(default)]
    pub state: Option<String>,
    /// Maximum number of waiting/stopped items to request per queue (1..=200, default 50).
    #[serde(default)]
    pub limit: Option<usize>,
    /// Pagination offset for waiting/stopped queues (default 0).
    #[serde(default)]
    pub offset: Option<i64>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct GidParams {
    /// Task GID returned by `add_download` or `list_downloads`.
    pub gid: String,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct SetSpeedLimitParams {
    /// Optional BitTorrent task GID. When omitted, updates global limits.
    #[serde(default)]
    pub gid: Option<String>,
    /// Download speed limit in bytes/sec (0 means unlimited).
    #[serde(default)]
    pub max_download_bps: Option<u64>,
    /// Upload speed limit in bytes/sec (0 means unlimited).
    #[serde(default)]
    pub max_upload_bps: Option<u64>,
}

#[derive(Clone)]
pub struct LimedlMcpServer {
    rpc: Arc<Aria2RpcClient>,
    download_root: Option<PathBuf>,
    tool_router: ToolRouter<Self>,
}

fn json_ok<T: Serialize>(value: &T) -> Result<CallToolResult, ErrorData> {
    let text = serde_json::to_string_pretty(value)
        .map_err(|e| ErrorData::internal_error(e.to_string(), None))?;
    Ok(CallToolResult::success(vec![ContentBlock::text(text)]))
}

fn validation_err(err: ValidationError) -> ErrorData {
    ErrorData::invalid_params(err.to_string(), None)
}

fn rpc_err(err: RpcClientError) -> ErrorData {
    ErrorData::internal_error(err.to_string(), None)
}

#[tool_router]
impl LimedlMcpServer {
    pub fn from_config(config: Config) -> Result<Self, reqwest::Error> {
        let rpc = Aria2RpcClient::new(
            config.rpc_url,
            config.rpc_secret,
            Duration::from_secs(config.timeout_secs),
        )?;
        Ok(Self::new(Arc::new(rpc), config.download_root))
    }

    pub fn new(rpc: Arc<Aria2RpcClient>, download_root: Option<PathBuf>) -> Self {
        Self {
            rpc,
            download_root,
            tool_router: Self::tool_router(),
        }
    }

    /// Add a new HTTP(S) or magnet download task to limedl and return its GID.
    #[tool(description = "Add an HTTP(S) or magnet download to limedl and return its task GID.")]
    async fn add_download(
        &self,
        Parameters(params): Parameters<AddDownloadParams>,
    ) -> Result<CallToolResult, ErrorData> {
        let primary = validate_download_url(&params.url).map_err(validation_err)?;
        let mut uris = vec![primary];
        if let Some(mirrors) = params.mirror_urls {
            for mirror in mirrors {
                let valid = validate_download_url(&mirror).map_err(validation_err)?;
                if !uris.contains(&valid) {
                    uris.push(valid);
                }
            }
        }

        let mut options = serde_json::Map::new();
        if let Some(dir) = resolve_safe_dir(self.download_root.as_deref(), params.subdir.as_deref())
            .map_err(validation_err)?
        {
            options.insert("dir".to_string(), Value::String(dir));
        }
        if let Some(out) =
            validate_file_name(params.file_name.as_deref()).map_err(validation_err)?
        {
            options.insert("out".to_string(), Value::String(out));
        }
        if let Some(retries) = params.max_retries {
            options.insert(
                "max-tries".to_string(),
                Value::String(retries.min(20).to_string()),
            );
        }
        if let Some(ua) = params
            .user_agent
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
        {
            options.insert("user-agent".to_string(), Value::String(ua.to_string()));
        }

        let gid = self.rpc.add_uri(uris, options).await.map_err(rpc_err)?;
        json_ok(&json!({ "gid": gid }))
    }

    /// List active, waiting, and/or stopped downloads with compact progress summaries.
    #[tool(
        description = "List limedl downloads filtered by state (all, active, waiting, stopped) with compact progress details."
    )]
    async fn list_downloads(
        &self,
        Parameters(params): Parameters<ListDownloadsParams>,
    ) -> Result<CallToolResult, ErrorData> {
        let state = params
            .state
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .unwrap_or("all")
            .to_ascii_lowercase();
        let limit = params.limit.unwrap_or(50).clamp(1, 200);
        let offset = params.offset.unwrap_or(0).max(0);

        let mut items: Vec<DownloadSummaryView> = Vec::new();
        match state.as_str() {
            "active" => {
                for raw in self.rpc.tell_active().await.map_err(rpc_err)? {
                    if let Some(view) = DownloadSummaryView::from_aria2_value(&raw) {
                        items.push(view);
                    }
                }
            }
            "waiting" => {
                for raw in self
                    .rpc
                    .tell_waiting(offset, limit)
                    .await
                    .map_err(rpc_err)?
                {
                    if let Some(view) = DownloadSummaryView::from_aria2_value(&raw) {
                        items.push(view);
                    }
                }
            }
            "stopped" => {
                for raw in self
                    .rpc
                    .tell_stopped(offset, limit)
                    .await
                    .map_err(rpc_err)?
                {
                    if let Some(view) = DownloadSummaryView::from_aria2_value(&raw) {
                        items.push(view);
                    }
                }
            }
            "all" => {
                let (active, waiting, stopped) = tokio::try_join!(
                    self.rpc.tell_active(),
                    self.rpc.tell_waiting(offset, limit),
                    self.rpc.tell_stopped(offset, limit),
                )
                .map_err(rpc_err)?;
                for raw in active.into_iter().chain(waiting).chain(stopped) {
                    if let Some(view) = DownloadSummaryView::from_aria2_value(&raw) {
                        items.push(view);
                    }
                }
            }
            other => {
                return Err(ErrorData::invalid_params(
                    format!("invalid state '{other}'; expected all, active, waiting, or stopped"),
                    None,
                ));
            }
        }

        json_ok(&json!({ "count": items.len(), "downloads": items }))
    }

    /// Get compact status and error details for a single download task.
    #[tool(description = "Get status, progress, speed, and error details for one download GID.")]
    async fn get_download_status(
        &self,
        Parameters(params): Parameters<GidParams>,
    ) -> Result<CallToolResult, ErrorData> {
        let gid = validate_gid(&params.gid).map_err(validation_err)?;
        let raw = self.rpc.tell_status(&gid).await.map_err(rpc_err)?;
        let view = DownloadSummaryView::from_aria2_value(&raw).ok_or_else(|| {
            ErrorData::internal_error("failed to parse tellStatus response", None)
        })?;
        json_ok(&view)
    }

    /// Pause an active or queued download task.
    #[tool(description = "Pause a download task by GID.")]
    async fn pause_download(
        &self,
        Parameters(params): Parameters<GidParams>,
    ) -> Result<CallToolResult, ErrorData> {
        let gid = validate_gid(&params.gid).map_err(validation_err)?;
        let result = self.rpc.pause(&gid).await.map_err(rpc_err)?;
        json_ok(&json!({ "gid": result, "action": "paused" }))
    }

    /// Resume a paused download task.
    #[tool(description = "Resume a paused download task by GID.")]
    async fn resume_download(
        &self,
        Parameters(params): Parameters<GidParams>,
    ) -> Result<CallToolResult, ErrorData> {
        let gid = validate_gid(&params.gid).map_err(validation_err)?;
        let result = self.rpc.unpause(&gid).await.map_err(rpc_err)?;
        json_ok(&json!({ "gid": result, "action": "resumed" }))
    }

    /// Remove a download task from limedl without deleting downloaded files on disk.
    #[tool(
        description = "Remove a download task from limedl by GID (task metadata only; does not delete files on disk)."
    )]
    async fn remove_download(
        &self,
        Parameters(params): Parameters<GidParams>,
    ) -> Result<CallToolResult, ErrorData> {
        let gid = validate_gid(&params.gid).map_err(validation_err)?;
        let result = self.rpc.remove(&gid).await.map_err(rpc_err)?;
        json_ok(&json!({ "gid": result, "action": "removed", "filesDeleted": false }))
    }

    /// Get aggregate download/upload speeds and task counts.
    #[tool(
        description = "Get global limedl download/upload speeds and active/waiting/stopped task counts."
    )]
    async fn get_global_stat(&self) -> Result<CallToolResult, ErrorData> {
        let raw = self.rpc.get_global_stat().await.map_err(rpc_err)?;
        let stat = GlobalStatView::from_aria2_value(&raw).ok_or_else(|| {
            ErrorData::internal_error("failed to parse getGlobalStat response", None)
        })?;
        json_ok(&stat)
    }

    /// Set global speed limits (or per-BT-task speed limits when `gid` is specified).
    #[tool(
        description = "Set global download/upload speed limits in bytes/sec (0 = unlimited), or per-task limits for a BitTorrent GID."
    )]
    async fn set_speed_limit(
        &self,
        Parameters(params): Parameters<SetSpeedLimitParams>,
    ) -> Result<CallToolResult, ErrorData> {
        if params.max_download_bps.is_none() && params.max_upload_bps.is_none() {
            return Err(ErrorData::invalid_params(
                "specify at least one of max_download_bps or max_upload_bps",
                None,
            ));
        }

        let mut options = serde_json::Map::new();
        if let Some(gid) = params.gid.as_deref() {
            let gid = validate_gid(gid).map_err(validation_err)?;
            if let Some(bps) = params.max_download_bps {
                options.insert(
                    "max-download-limit".to_string(),
                    Value::String(bps.to_string()),
                );
            }
            if let Some(bps) = params.max_upload_bps {
                options.insert(
                    "max-upload-limit".to_string(),
                    Value::String(bps.to_string()),
                );
            }
            let result = self
                .rpc
                .change_option(&gid, options)
                .await
                .map_err(rpc_err)?;
            json_ok(&json!({ "gid": gid, "result": result }))
        } else {
            if let Some(bps) = params.max_download_bps {
                options.insert(
                    "max-overall-download-limit".to_string(),
                    Value::String(bps.to_string()),
                );
            }
            if let Some(bps) = params.max_upload_bps {
                options.insert(
                    "max-overall-upload-limit".to_string(),
                    Value::String(bps.to_string()),
                );
            }
            let result = self
                .rpc
                .change_global_option(options)
                .await
                .map_err(rpc_err)?;
            json_ok(&json!({ "scope": "global", "result": result }))
        }
    }
}

#[tool_handler(router = self.tool_router)]
impl ServerHandler for LimedlMcpServer {
    fn get_info(&self) -> ServerConfig {
        ServerConfig::new(ServerCapabilities::builder().enable_tools().build()).with_instructions(
            "Bridge to a running limedl download manager via Aria2 JSON-RPC. \
             Only http, https, and magnet URLs are accepted; arbitrary directory writes \
             and daemon shutdown are intentionally disabled.",
        )
    }
}
