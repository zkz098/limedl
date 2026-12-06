use std::path::PathBuf;

use serde_json::Value;

use crate::context::RpcContext;
use crate::jsonrpc::{ERR_INTERNAL, ERR_INVALID_PARAMS, JsonRpcError, make_error};

/// Static compatibility defaults returned alongside live `AppSettings` values
/// so third-party AriaNg UIs can render every `aria2GlobalAvailableOptions`
/// key (such as Metalink, FTP, and unmapped low-level aria2 knobs) without
/// errors. Options backed by real engine settings are overlaid in
/// [`aria2_global_options`].
const ARIA2NG_COMPAT_DEFAULTS: &[(&str, &str)] = &[
    // basic
    ("check-integrity", "false"),
    ("continue", "true"),
    // http / ftp / sftp
    ("all-proxy-user", ""),
    ("all-proxy-passwd", ""),
    ("connect-timeout", "60"),
    ("dry-run", "false"),
    ("lowest-speed-limit", "0"),
    ("max-file-not-found", "0"),
    ("min-split-size", "20M"),
    ("netrc-path", ""),
    ("no-netrc", "true"),
    ("no-proxy", ""),
    ("proxy-method", "get"),
    ("remote-time", "false"),
    ("reuse-uri", "true"),
    ("retry-wait", "0"),
    ("server-stat-of", ""),
    ("server-stat-timeout", "86400"),
    ("stream-piece-selector", "default"),
    ("timeout", "60"),
    ("uri-selector", "feedback"),
    // http
    ("check-certificate", "true"),
    ("http-accept-gzip", "true"),
    ("http-auth-challenge", "false"),
    ("http-no-cache", "false"),
    ("http-user", ""),
    ("http-passwd", ""),
    ("http-proxy-user", ""),
    ("http-proxy-passwd", ""),
    ("https-proxy-user", ""),
    ("https-proxy-passwd", ""),
    ("referer", ""),
    ("enable-http-keep-alive", "true"),
    ("enable-http-pipelining", "false"),
    ("header", ""),
    ("save-cookies", ""),
    ("use-head", "false"),
    // ftp / sftp (unimplemented in limedl engine; AriaNg compatibility only)
    ("ftp-user", ""),
    ("ftp-passwd", ""),
    ("ftp-pasv", "true"),
    ("ftp-proxy-user", ""),
    ("ftp-proxy-passwd", ""),
    ("ftp-type", "binary"),
    ("ftp-reuse-connection", "true"),
    ("ssh-host-key-md", ""),
    // bittorrent (aria2-specific defaults not exposed in AppSettings)
    ("bt-detach-seed-only", "false"),
    ("bt-enable-hook-after-hash-check", "true"),
    ("bt-enable-lpd", "false"),
    ("bt-exclude-tracker", ""),
    ("bt-external-ip", ""),
    ("bt-force-encryption", "false"),
    ("bt-hash-check-seed", "true"),
    ("bt-load-saved-metadata", "false"),
    ("bt-max-open-files", "100"),
    ("bt-metadata-only", "false"),
    ("bt-min-crypto-level", "plain"),
    ("bt-prioritize-piece", ""),
    ("bt-remove-unselected-file", "false"),
    ("bt-require-crypto", "false"),
    ("bt-request-peer-speed-limit", "51200"),
    ("bt-save-metadata", "false"),
    ("bt-seed-unverified", "false"),
    ("bt-stop-timeout", "0"),
    ("bt-tracker-connect-timeout", "60"),
    ("bt-tracker-interval", "0"),
    ("bt-tracker-timeout", "60"),
    ("dht-file-path", ""),
    ("dht-file-path6", ""),
    ("dht-message-timeout", "10"),
    ("enable-peer-exchange", "true"),
    ("follow-torrent", "true"),
    ("max-upload-limit", "0"),
    ("peer-id-prefix", "A2-1-37-0-"),
    ("peer-agent", ""),
    ("seed-time", ""),
    // metalink (not implemented in limedl engine; AriaNg form compatibility)
    ("follow-metalink", "true"),
    ("metalink-base-uri", ""),
    ("metalink-language", ""),
    ("metalink-location", ""),
    ("metalink-os", ""),
    ("metalink-version", ""),
    ("metalink-preferred-protocol", "https"),
    ("metalink-enable-unique-protocol", "true"),
    // rpc
    ("enable-rpc", "true"),
    ("pause-metadata", "false"),
    ("rpc-max-request-size", "1M"),
    ("rpc-save-upload-metadata", "true"),
    ("rpc-secure", "false"),
    // advanced
    ("allow-overwrite", "false"),
    ("allow-piece-length-change", "false"),
    ("always-resume", "true"),
    ("async-dns", "true"),
    ("auto-file-renaming", "true"),
    ("auto-save-interval", "60"),
    ("conditional-get", "false"),
    ("conf-path", ""),
    ("content-disposition-default-utf8", "false"),
    ("daemon", "false"),
    ("deferred-input", "false"),
    ("disk-cache", "0"),
    ("download-result", "default"),
    ("dscp", "0"),
    ("rlimit-nofile", "1024"),
    ("enable-color", "true"),
    ("enable-mmap", "false"),
    ("event-poll", "epoll"),
    ("file-allocation", "none"),
    ("force-save", "false"),
    ("save-not-found", "true"),
    ("hash-check-only", "false"),
    ("human-readable", "true"),
    ("keep-unfinished-download-result", "true"),
    ("max-download-result", "1000"),
    ("max-mmap-limit", "9223372036854775807"),
    ("max-resume-failure-tries", "0"),
    ("min-tls-version", "TLSv1.2"),
    ("optimize-concurrent-downloads", "false"),
    ("piece-length", "1M"),
    ("show-console-readout", "true"),
    ("summary-interval", "60"),
    ("max-download-limit", "0"),
    ("no-conf", "false"),
    ("no-file-allocation-limit", "5M"),
    ("parameterized-uri", "false"),
    ("quiet", "false"),
    ("realtime-chunk-checksum", "true"),
    ("remove-control-file", "false"),
    ("save-session", ""),
    ("save-session-interval", "0"),
    ("socket-recv-buffer-size", "0"),
    ("stop", "0"),
    ("truncate-console-readout", "true"),
];

/// aria2 global options exposed to clients such as AriaNg.
///
/// Seeds unmapped keys from [`ARIA2NG_COMPAT_DEFAULTS`] first and then overlays
/// live values derived from [`AppSettings`](crate::types::AppSettings). Every
/// option value is serialized as a string to match aria2's wire protocol.
pub(super) fn aria2_global_options(
    settings: &crate::types::AppSettings,
) -> serde_json::Map<String, Value> {
    use crate::types::{LogLevel, ProxyMode, SchedulerMode};

    fn flag(value: bool) -> String {
        if value {
            "true".to_string()
        } else {
            "false".to_string()
        }
    }

    let split = settings
        .scheduler
        .automatic
        .max_threads_per_task
        .to_string();
    let max_concurrent = match settings.scheduler.mode {
        SchedulerMode::Traditional => settings.scheduler.traditional.max_parallel_tasks,
        SchedulerMode::Automatic => settings.scheduler.automatic.max_parallel_threads,
    }
    .to_string();
    let proxy = if matches!(settings.proxy.mode, ProxyMode::Manual) {
        settings.proxy.manual_url.clone()
    } else {
        String::new()
    };
    let bt = &settings.bt;
    let listen_port = bt
        .listen_port
        .map(|port| port.to_string())
        .or_else(|| {
            bt.listen_port_range
                .map(|range| format!("{}-{}", range.start, range.end))
        })
        .unwrap_or_default();
    let log_level = match settings.logging.level {
        LogLevel::Trace | LogLevel::Debug => "debug",
        LogLevel::Info => "notice",
        LogLevel::Warn => "warn",
        LogLevel::Error => "error",
    }
    .to_string();
    let rpc = &settings.aria2_rpc;

    let mut options = serde_json::Map::new();
    for &(key, default_val) in ARIA2NG_COMPAT_DEFAULTS {
        options.insert(key.to_string(), Value::String(default_val.to_string()));
    }

    let live_pairs: &[(&str, String)] = &[
        ("dir", settings.download.default_download_dir.clone()),
        ("log", settings.logging.file_path.clone()),
        ("max-concurrent-downloads", max_concurrent),
        ("all-proxy", proxy.clone()),
        ("max-connection-per-server", split.clone()),
        (
            "max-tries",
            settings.download.default_max_retries.to_string(),
        ),
        ("split", split),
        ("http-proxy", proxy.clone()),
        ("https-proxy", proxy.clone()),
        ("user-agent", settings.download.default_user_agent.clone()),
        ("ftp-proxy", proxy),
        ("bt-max-peers", bt.max_peers_per_torrent.to_string()),
        ("bt-tracker", bt.tracker_list.clone()),
        ("dht-listen-port", listen_port.clone()),
        ("enable-dht", flag(bt.dht_enabled)),
        ("enable-dht6", flag(bt.dht_enabled && bt.enable_ipv6)),
        ("listen-port", listen_port),
        (
            "max-overall-upload-limit",
            bt.global_upload_rate_limit.to_string(),
        ),
        ("seed-ratio", bt.upload_ratio_limit.to_string()),
        ("rpc-allow-origin-all", flag(rpc.allow_any_origin)),
        (
            "rpc-listen-all",
            flag(!crate::is_loopback_bind_address(&rpc.listen_address)),
        ),
        ("rpc-listen-port", rpc.port.to_string()),
        ("console-log-level", log_level.clone()),
        ("disable-ipv6", flag(!bt.enable_ipv6)),
        ("log-level", log_level),
        (
            "max-overall-download-limit",
            settings.global_speed_limit_bps.to_string(),
        ),
    ];

    for (key, value) in live_pairs {
        options.insert((*key).to_string(), Value::String(value.clone()));
    }
    options
}

pub async fn handle_get_global_option(ctx: &RpcContext) -> Result<Value, JsonRpcError> {
    let settings = if ctx.dispatcher.settings_service().is_some() {
        ctx.dispatcher
            .get_settings()
            .await
            .map_err(|e| make_error(ERR_INTERNAL, e.to_string()))?
    } else {
        let dm = ctx
            .http()
            .ok_or_else(|| make_error(ERR_INTERNAL, "HTTP backend not available"))?;
        dm.settings()
            .await
            .map_err(|e| make_error(ERR_INTERNAL, e.to_string()))?
    };

    Ok(Value::Object(aria2_global_options(&settings)))
}

pub async fn handle_change_global_option(
    ctx: &RpcContext,
    params: Vec<Value>,
) -> Result<Value, JsonRpcError> {
    let options = params
        .first()
        .and_then(|v| v.as_object())
        .ok_or_else(|| make_error(ERR_INVALID_PARAMS, "Missing options object"))?;

    if ctx.dispatcher.settings_service().is_some() {
        let mut validation_err: Option<JsonRpcError> = None;
        let result = ctx
            .dispatcher
            .save_settings_with(|settings| {
                for (key, value) in options {
                    if let Some(raw) = value.as_str()
                        && let Err(rpc_err) = apply_global_option(settings, key, raw)
                    {
                        let msg = rpc_err.message.clone();
                        validation_err = Some(rpc_err);
                        return Err(limedl_types::error::DownloadError::InvalidResponse(msg));
                    }
                }
                Ok(())
            })
            .await;

        if let Some(rpc_err) = validation_err {
            return Err(rpc_err);
        }
        result.map_err(|e| make_error(ERR_INTERNAL, e.to_string()))?;
    } else {
        let dm = ctx
            .http()
            .ok_or_else(|| make_error(ERR_INTERNAL, "HTTP backend not available"))?;
        let mut settings = dm
            .settings()
            .await
            .map_err(|e| make_error(ERR_INTERNAL, e.to_string()))?;

        for (key, value) in options {
            if let Some(raw) = value.as_str() {
                apply_global_option(&mut settings, key, raw)?;
            }
        }

        ctx.registry
            .update_all_settings(&settings)
            .await
            .map_err(|e| make_error(ERR_INTERNAL, e.to_string()))?;
    }

    Ok(Value::String("OK".to_string()))
}

fn apply_global_option(
    settings: &mut crate::types::AppSettings,
    key: &str,
    raw: &str,
) -> Result<(), JsonRpcError> {
    match key {
        "dir" => apply_dir_option(settings, raw)?,
        "max-concurrent-downloads" => {
            if let Ok(n) = raw.parse::<usize>() {
                // aria2's `max-concurrent-downloads` is the cap the scheduler actually
                // enforces, which depends on limedl's active scheduler mode.
                match settings.scheduler.mode {
                    crate::types::SchedulerMode::Traditional => {
                        settings.scheduler.traditional.max_parallel_tasks = n;
                    }
                    crate::types::SchedulerMode::Automatic => {
                        settings.scheduler.automatic.max_parallel_threads = n;
                    }
                }
            }
        }
        "max-overall-download-limit" => {
            if let Ok(bps) = raw.parse::<u64>() {
                settings.global_speed_limit_bps = bps;
            }
        }
        "max-overall-upload-limit" => {
            if let Ok(bps) = raw.parse::<u64>() {
                settings.bt.global_upload_rate_limit = bps;
            }
        }
        "split" | "max-connection-per-server" => {
            if let Ok(threads) = raw.parse::<usize>() {
                settings.scheduler.automatic.max_threads_per_task = threads.clamp(1, 32);
            }
        }
        "max-tries" => {
            if let Ok(retries) = raw.parse::<u32>() {
                settings.download.default_max_retries = retries.min(20);
            }
        }
        "user-agent" => {
            let trimmed = raw.trim();
            if !trimmed.is_empty() {
                settings.download.default_user_agent = trimmed.to_string();
            }
        }
        _ => apply_bt_global_option(&mut settings.bt, key, raw),
    }
    Ok(())
}

fn apply_dir_option(
    settings: &mut crate::types::AppSettings,
    raw: &str,
) -> Result<(), JsonRpcError> {
    let dir = raw.trim();
    if dir.is_empty() {
        return Err(make_error(ERR_INVALID_PARAMS, "dir cannot be empty"));
    }
    if !PathBuf::from(dir).is_absolute() {
        return Err(make_error(
            ERR_INVALID_PARAMS,
            "dir must be an absolute path",
        ));
    }
    settings.download.default_download_dir = dir.to_string();
    Ok(())
}

fn apply_bt_global_option(bt: &mut crate::types::BtSettings, key: &str, raw: &str) {
    match key {
        "enable-dht" => bt.dht_enabled = raw == "true",
        "bt-max-peers" => {
            if let Ok(max_peers) = raw.parse::<u32>() {
                bt.max_peers_per_torrent = max_peers;
            }
        }
        "seed-ratio" => {
            if let Ok(seed_ratio) = raw.parse::<f64>() {
                bt.upload_ratio_limit = seed_ratio;
            }
        }
        "bt-tracker" => bt.tracker_list = raw.to_string(),
        "listen-port" => {
            if let Ok(port) = raw.parse::<u16>() {
                bt.listen_port = Some(port);
            }
        }
        _ => {}
    }
}
