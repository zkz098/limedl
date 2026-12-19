//! Compact, agent-friendly views converted from Aria2 JSON-RPC payloads.

use serde::Serialize;
use serde_json::Value;

/// Condensed status for one download task.
#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct DownloadSummaryView {
    pub gid: String,
    pub status: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub file_name: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub dir: Option<String>,
    pub total_bytes: u64,
    pub completed_bytes: u64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub progress_percent: Option<f64>,
    pub download_speed_bps: f64,
    pub upload_speed_bps: f64,
    pub connections: u64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error_code: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error_message: Option<String>,
}

/// Global aggregate statistics from `aria2.getGlobalStat`.
#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct GlobalStatView {
    pub download_speed_bps: f64,
    pub upload_speed_bps: f64,
    pub num_active: u64,
    pub num_waiting: u64,
    pub num_stopped: u64,
}

fn parse_u64(v: Option<&Value>) -> u64 {
    match v {
        Some(Value::String(s)) => s.parse::<u64>().unwrap_or(0),
        Some(Value::Number(n)) => n.as_u64().unwrap_or(0),
        _ => 0,
    }
}

fn parse_f64(v: Option<&Value>) -> f64 {
    match v {
        Some(Value::String(s)) => s.parse::<f64>().unwrap_or(0.0),
        Some(Value::Number(n)) => n.as_f64().unwrap_or(0.0),
        _ => 0.0,
    }
}

fn non_empty_str(v: Option<&Value>) -> Option<String> {
    v.and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(String::from)
}

/// Extract a human-readable name from either `bittorrent.info.name` or `files[0].path`.
fn extract_file_name(obj: &serde_json::Map<String, Value>) -> Option<String> {
    if let Some(name) = obj
        .get("bittorrent")
        .and_then(|bt| bt.get("info"))
        .and_then(|info| info.get("name"))
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        return Some(name.to_string());
    }
    let path = obj
        .get("files")
        .and_then(Value::as_array)
        .and_then(|arr| arr.first())
        .and_then(|f| f.get("path"))
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())?;
    let base = path.rsplit(['/', '\\']).next().unwrap_or(path);
    (!base.is_empty()).then(|| base.to_string())
}

impl DownloadSummaryView {
    pub fn from_aria2_value(value: &Value) -> Option<Self> {
        let obj = value.as_object()?;
        let total_bytes = parse_u64(obj.get("totalLength"));
        let completed_bytes = parse_u64(obj.get("completedLength"));
        let progress_percent = (total_bytes > 0).then(|| {
            let pct = (completed_bytes as f64 / total_bytes as f64) * 100.0;
            (pct * 100.0).round() / 100.0
        });
        let error_message = non_empty_str(obj.get("errorMessage"));
        let error_code =
            non_empty_str(obj.get("errorCode")).filter(|c| c != "0" || error_message.is_some());

        Some(Self {
            gid: non_empty_str(obj.get("gid")).unwrap_or_default(),
            status: non_empty_str(obj.get("status")).unwrap_or_else(|| "unknown".into()),
            file_name: extract_file_name(obj),
            dir: non_empty_str(obj.get("dir")),
            total_bytes,
            completed_bytes,
            progress_percent,
            download_speed_bps: parse_f64(obj.get("downloadSpeed")),
            upload_speed_bps: parse_f64(obj.get("uploadSpeed")),
            connections: parse_u64(obj.get("connections")),
            error_code,
            error_message,
        })
    }
}

impl GlobalStatView {
    pub fn from_aria2_value(value: &Value) -> Option<Self> {
        let obj = value.as_object()?;
        Some(Self {
            download_speed_bps: parse_f64(obj.get("downloadSpeed")),
            upload_speed_bps: parse_f64(obj.get("uploadSpeed")),
            num_active: parse_u64(obj.get("numActive")),
            num_waiting: parse_u64(obj.get("numWaiting")),
            num_stopped: parse_u64(obj.get("numStopped")),
        })
    }
}

/// Aria2 status keys requested on list/status queries to keep payloads small.
pub const COMPACT_STATUS_KEYS: &[&str] = &[
    "gid",
    "status",
    "totalLength",
    "completedLength",
    "downloadSpeed",
    "uploadSpeed",
    "connections",
    "dir",
    "files",
    "bittorrent",
    "errorCode",
    "errorMessage",
];
