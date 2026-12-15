use super::*;
use crate::types::{
    BtPortRange, ChecksumMode, MatchType, ReplacementMode, default_http_user_agent,
};
use proptest::prelude::*;
use std::io::Write;
use tempfile::tempdir;

// -----------------------------------------------------------------------
// normalize_proxy_settings
// -----------------------------------------------------------------------
#[test]
fn test_normalize_proxy_disabled_clears_url() {
    let input = ProxySettings {
        mode: ProxyMode::Disabled,
        manual_url: "http://should-be-cleared".into(),
    };
    let result = normalize_proxy_settings(input).unwrap();
    assert_eq!(result.mode, ProxyMode::Disabled);
    assert!(result.manual_url.is_empty());
}

#[test]
fn test_normalize_proxy_system_clears_url() {
    let input = ProxySettings {
        mode: ProxyMode::System,
        manual_url: "http://should-be-cleared".into(),
    };
    let result = normalize_proxy_settings(input).unwrap();
    assert_eq!(result.mode, ProxyMode::System);
    assert!(result.manual_url.is_empty());
}

#[test]
fn test_normalize_proxy_manual_valid_url_ok() {
    let input = ProxySettings {
        mode: ProxyMode::Manual,
        manual_url: "http://proxy:8080".into(),
    };
    let result = normalize_proxy_settings(input).unwrap();
    assert_eq!(result.mode, ProxyMode::Manual);
    assert_eq!(result.manual_url, "http://proxy:8080");
}

#[test]
fn test_normalize_proxy_manual_empty_url_err() {
    let input = ProxySettings {
        mode: ProxyMode::Manual,
        manual_url: String::new(),
    };
    let err = normalize_proxy_settings(input).unwrap_err();
    assert!(matches!(err, DownloadError::InvalidProxy(_)));
}

#[test]
fn test_normalize_proxy_manual_invalid_url_err() {
    let input = ProxySettings {
        mode: ProxyMode::Manual,
        manual_url: "not-a-url".into(),
    };
    let err = normalize_proxy_settings(input).unwrap_err();
    assert!(matches!(err, DownloadError::InvalidProxy(_)));
}

#[test]
fn test_normalize_proxy_manual_url_trimmed() {
    let input = ProxySettings {
        mode: ProxyMode::Manual,
        manual_url: "  http://proxy:8080  ".into(),
    };
    let result = normalize_proxy_settings(input).unwrap();
    assert_eq!(result.manual_url, "http://proxy:8080");
}

// -----------------------------------------------------------------------
// normalize_min_threads
// -----------------------------------------------------------------------
#[test]
fn test_normalize_min_threads_zero_with_max_eight() {
    assert_eq!(normalize_min_threads(0, 8), 1);
}

#[test]
fn test_normalize_min_threads_zero_with_max_one() {
    assert_eq!(normalize_min_threads(0, 1), 1);
}

#[test]
fn test_normalize_min_threads_within_range() {
    assert_eq!(normalize_min_threads(3, 8), 3);
}

#[test]
fn test_normalize_min_threads_clamped_to_max() {
    assert_eq!(normalize_min_threads(10, 8), 8);
}

#[test]
fn test_normalize_min_threads_zero_with_max_two() {
    assert_eq!(normalize_min_threads(0, 2), 1);
}

// -----------------------------------------------------------------------
// normalize_logging_settings
// -----------------------------------------------------------------------
#[test]
fn test_normalize_logging_retention_count_clamped() {
    let input = LogSettings {
        retention_count: Some(500),
        ..LogSettings::default()
    };
    let result = normalize_logging_settings(input);
    assert_eq!(result.retention_count, Some(500));

    let input = LogSettings {
        retention_count: Some(2000),
        ..LogSettings::default()
    };
    let result = normalize_logging_settings(input);
    assert_eq!(result.retention_count, Some(1000));

    let input = LogSettings {
        retention_count: Some(0),
        ..LogSettings::default()
    };
    let result = normalize_logging_settings(input);
    assert_eq!(result.retention_count, Some(0));
}

#[test]
fn test_normalize_logging_retention_days_clamped() {
    let input = LogSettings {
        retention_days: Some(365),
        ..LogSettings::default()
    };
    let result = normalize_logging_settings(input);
    assert_eq!(result.retention_days, Some(365));

    let input = LogSettings {
        retention_days: Some(5000),
        ..LogSettings::default()
    };
    let result = normalize_logging_settings(input);
    assert_eq!(result.retention_days, Some(3650));

    let input = LogSettings {
        retention_days: Some(0),
        ..LogSettings::default()
    };
    let result = normalize_logging_settings(input);
    assert_eq!(result.retention_days, Some(0));
}

#[test]
fn test_normalize_logging_file_path_trimmed() {
    let input = LogSettings {
        file_path: "  /var/log/app/  ".into(),
        ..LogSettings::default()
    };
    let result = normalize_logging_settings(input);
    assert_eq!(result.file_path, "/var/log/app/");
}

#[test]
fn test_normalize_logging_none_preserved() {
    let input = LogSettings {
        retention_count: None,
        retention_days: None,
        ..LogSettings::default()
    };
    let result = normalize_logging_settings(input);
    assert!(result.retention_count.is_none());
    assert!(result.retention_days.is_none());
}

// -----------------------------------------------------------------------
// normalize_download_dir
// -----------------------------------------------------------------------
#[test]
fn test_normalize_download_dir_empty() {
    assert_eq!(normalize_download_dir(""), "");
}

#[test]
fn test_normalize_download_dir_whitespace_only() {
    assert_eq!(normalize_download_dir("   \t  "), "");
}

#[test]
fn test_normalize_download_dir_relative_path() {
    assert_eq!(normalize_download_dir("downloads"), "");
}

#[cfg(unix)]
#[test]
fn test_normalize_download_dir_absolute_unix() {
    assert_eq!(
        normalize_download_dir("/home/user/downloads"),
        "/home/user/downloads"
    );
}

#[cfg(windows)]
#[test]
fn test_normalize_download_dir_absolute_unix_is_not_absolute_on_windows() {
    assert_eq!(normalize_download_dir("/home/user/downloads"), "",);
}

#[cfg(windows)]
#[test]
fn test_normalize_download_dir_absolute_windows() {
    assert_eq!(
        normalize_download_dir(r"C:\Users\test\downloads"),
        r"C:\Users\test\downloads"
    );
}

#[cfg(windows)]
#[test]
fn test_normalize_download_dir_absolute_windows_forward_slashes() {
    // On Windows, `C:/Users/test/downloads` is also absolute
    assert_eq!(
        normalize_download_dir("C:/Users/test/downloads"),
        "C:/Users/test/downloads"
    );
}

// -----------------------------------------------------------------------
// normalize_tracker_list
// -----------------------------------------------------------------------
#[test]
fn test_normalize_tracker_list_dedup_sorted() {
    let input = "udp://tracker.opentrackr.org:1337\nhttp://tracker.example.com\nudp://tracker.opentrackr.org:1337";
    let result = normalize_tracker_list(input).unwrap();
    let lines: Vec<&str> = result.lines().collect();
    assert_eq!(lines.len(), 2);
    assert_eq!(lines[0], "http://tracker.example.com/");
    assert_eq!(lines[1], "udp://tracker.opentrackr.org:1337");
}

#[test]
fn test_normalize_tracker_list_empty() {
    let result = normalize_tracker_list("").unwrap();
    assert!(result.is_empty());
}

#[test]
fn test_normalize_tracker_list_invalid_scheme() {
    let err = normalize_tracker_list("ftp://tracker.example.com").unwrap_err();
    assert!(matches!(err, DownloadError::InvalidResponse(_)));
    assert!(err.to_string().contains("unsupported tracker scheme"));
}

#[test]
fn test_normalize_tracker_list_empty_lines_filtered() {
    let input = "udp://tracker.opentrackr.org:1337\n\n\nhttp://example.com\n";
    let result = normalize_tracker_list(input).unwrap();
    let lines: Vec<&str> = result.lines().collect();
    assert_eq!(lines.len(), 2);
}

#[test]
fn test_normalize_tracker_list_lines_trimmed() {
    let input = "  udp://tracker.opentrackr.org:1337  \n  http://example.com  ";
    let result = normalize_tracker_list(input).unwrap();
    let lines: Vec<&str> = result.lines().collect();
    assert_eq!(lines.len(), 2);
}

#[test]
fn test_normalize_tracker_list_unsupported_scheme_err() {
    let err = normalize_tracker_list("ws://tracker.example.com").unwrap_err();
    assert!(matches!(err, DownloadError::InvalidResponse(_)));
}

// -----------------------------------------------------------------------
// normalize_tracker_list_url
// -----------------------------------------------------------------------
#[test]
fn test_normalize_tracker_list_url_empty_returns_default() {
    let result = normalize_tracker_list_url("").unwrap();
    assert_eq!(result, default_tracker_list_url());
}

#[test]
fn test_normalize_tracker_list_url_valid_http() {
    let result = normalize_tracker_list_url("http://example.com/list.txt").unwrap();
    assert_eq!(result, "http://example.com/list.txt");
}

#[test]
fn test_normalize_tracker_list_url_valid_https() {
    let result = normalize_tracker_list_url("https://trackers.example.com/best.txt").unwrap();
    assert_eq!(result, "https://trackers.example.com/best.txt");
}

#[test]
fn test_normalize_tracker_list_url_invalid_scheme() {
    let err = normalize_tracker_list_url("ftp://example.com/list.txt").unwrap_err();
    assert!(matches!(err, DownloadError::InvalidResponse(_)));
}

#[test]
fn test_normalize_tracker_list_url_invalid_url() {
    let err = normalize_tracker_list_url("not a url").unwrap_err();
    assert!(matches!(err, DownloadError::InvalidResponse(_)));
}

// -----------------------------------------------------------------------
// resolve_user_agent
// -----------------------------------------------------------------------
#[test]
fn test_resolve_user_agent_custom() {
    let result = resolve_user_agent(Some("MyAgent/1.0"), "Default/1.0").unwrap();
    assert_eq!(result, "MyAgent/1.0");
}

#[test]
fn test_resolve_user_agent_falls_back_to_default() {
    let result = resolve_user_agent(None, "Default/1.0").unwrap();
    assert_eq!(result, "Default/1.0");
}

#[test]
fn test_resolve_user_agent_empty_string_falls_back() {
    let result = resolve_user_agent(Some(""), "Default/1.0").unwrap();
    assert_eq!(result, "Default/1.0");
}

#[test]
fn test_resolve_user_agent_whitespace_falls_back() {
    let result = resolve_user_agent(Some("   "), "Default/1.0").unwrap();
    assert_eq!(result, "Default/1.0");
}

// -----------------------------------------------------------------------
// normalize_bt_settings
// -----------------------------------------------------------------------
#[test]
fn test_normalize_bt_empty_tracker_list_ok() {
    let input = BtSettings {
        tracker_list: String::new(),
        ..BtSettings::default()
    };
    let result = normalize_bt_settings(input).unwrap();
    assert!(result.tracker_list.is_empty());
}

#[test]
fn test_normalize_bt_upload_limit_clamped() {
    const MAX_UPLOAD_LIMIT_BYTES: u64 = 10 * 1024 * 1024 * 1024 * 1024; // 10 TiB
    let input = BtSettings {
        upload_limit_bytes: MAX_UPLOAD_LIMIT_BYTES + 1,
        ..BtSettings::default()
    };
    let result = normalize_bt_settings(input).unwrap();
    assert_eq!(result.upload_limit_bytes, MAX_UPLOAD_LIMIT_BYTES);

    let input = BtSettings {
        upload_limit_bytes: u64::MAX,
        ..BtSettings::default()
    };
    let result = normalize_bt_settings(input).unwrap();
    assert_eq!(result.upload_limit_bytes, MAX_UPLOAD_LIMIT_BYTES);
}

#[test]
fn test_normalize_bt_upload_ratio_clamped() {
    let input = BtSettings {
        upload_ratio_limit: 200.0,
        ..BtSettings::default()
    };
    let result = normalize_bt_settings(input).unwrap();
    assert!((result.upload_ratio_limit - 100.0).abs() < f64::EPSILON);
}

#[test]
fn test_normalize_bt_upload_ratio_nan_inf() {
    let input = BtSettings {
        upload_ratio_limit: f64::NAN,
        ..BtSettings::default()
    };
    let result = normalize_bt_settings(input).unwrap();
    assert!((result.upload_ratio_limit - 0.0).abs() < f64::EPSILON);

    let input = BtSettings {
        upload_ratio_limit: f64::INFINITY,
        ..BtSettings::default()
    };
    let result = normalize_bt_settings(input).unwrap();
    assert!((result.upload_ratio_limit - 0.0).abs() < f64::EPSILON);

    let input = BtSettings {
        upload_ratio_limit: f64::NEG_INFINITY,
        ..BtSettings::default()
    };
    let result = normalize_bt_settings(input).unwrap();
    assert!((result.upload_ratio_limit - 0.0).abs() < f64::EPSILON);
}

#[test]
fn test_normalize_bt_listen_port_range_start_gt_end_err() {
    let input = BtSettings {
        listen_port_range: Some(BtPortRange {
            start: 7000,
            end: 6000,
        }),
        ..BtSettings::default()
    };
    let err = normalize_bt_settings(input).unwrap_err();
    assert!(err.to_string().contains("listen_port_range"));
}

#[test]
fn test_normalize_bt_listen_port_range_below_1025_err() {
    let input = BtSettings {
        listen_port_range: Some(BtPortRange {
            start: 1024,
            end: 2048,
        }),
        ..BtSettings::default()
    };
    let err = normalize_bt_settings(input).unwrap_err();
    assert!(err.to_string().contains("listen_port_range"));
}

#[test]
fn test_normalize_bt_listen_port_below_1024_filtered() {
    let input = BtSettings {
        listen_port: Some(1023),
        ..BtSettings::default()
    };
    let result = normalize_bt_settings(input).unwrap();
    assert!(result.listen_port.is_none());
}

#[test]
fn test_normalize_bt_listen_port_none_preserved() {
    let input = BtSettings {
        listen_port: None,
        ..BtSettings::default()
    };
    let result = normalize_bt_settings(input).unwrap();
    assert!(result.listen_port.is_none());
}

#[test]
fn test_normalize_bt_valid_port_range_and_settings_ok() {
    let input = BtSettings {
        listen_port_range: Some(BtPortRange {
            start: 6881,
            end: 6889,
        }),
        listen_port: Some(6881),
        ..BtSettings::default()
    };
    let result = normalize_bt_settings(input).unwrap();
    assert_eq!(
        result.listen_port_range,
        Some(BtPortRange {
            start: 6881,
            end: 6889
        })
    );
    assert_eq!(result.listen_port, Some(6881));
}

#[test]
fn test_normalize_bt_engine_tuning_roundtrip() {
    let input = BtSettings {
        max_peers_per_torrent: 256,
        ..BtSettings::default()
    };
    let result = normalize_bt_settings(input).unwrap();
    assert_eq!(result.max_peers_per_torrent, 256);
}

#[test]
fn test_normalize_bt_engine_tuning_clamped() {
    let input = BtSettings {
        max_peers_per_torrent: 99999,
        max_downloads: 99999,
        ..BtSettings::default()
    };
    let result = normalize_bt_settings(input).unwrap();
    assert_eq!(result.max_peers_per_torrent, 4096);
    assert_eq!(result.max_downloads, 1000);
}

#[test]
fn test_normalize_bt_blocklist_fields() {
    let input = BtSettings {
        blocklist_enabled: true,
        blocklist_path: String::from("  /path/to/blocklist.dat  "),
        ..BtSettings::default()
    };
    let result = normalize_bt_settings(input).unwrap();
    assert!(result.blocklist_enabled);
    assert_eq!(result.blocklist_path, "/path/to/blocklist.dat");
}

// -----------------------------------------------------------------------
// load_settings
// -----------------------------------------------------------------------
#[test]
fn test_load_settings_file_not_found_returns_default() {
    let dir = tempdir().unwrap();
    let path = dir.path().join("nonexistent.json");
    let result = load_settings(&path).unwrap();
    // Compare with default
    let default = AppSettings::default();
    assert_eq!(result.proxy.mode, default.proxy.mode);
    assert_eq!(result.proxy.manual_url, default.proxy.manual_url);
}

#[test]
fn test_load_settings_valid_json_full_fields() {
    let dir = tempdir().unwrap();
    let path = dir.path().join("settings.json");
    let json = r#"{
            "appearance": {"themeColor": "lime", "backgroundOpacity": "default", "colorMode": "system", "showDetailInfo": true, "sortKey": "added_at", "sortDirection": "desc", "compactView": false, "visibleColumns": ["file", "size", "downloaded", "status", "progress", "speed", "eta"]},
            "proxy": {"mode": "manual", "manualUrl": "http://proxy:8080"},
            "scheduler": {"mode": "automatic", "traditional": {"maxParallelTasks": 3}, "automatic": {"maxParallelThreads": 8, "maxThreadsPerTask": 4, "minThreadsPerTask": 2, "adaptiveProfile": "balanced"}},
            "download": {"defaultDownloadDir": "", "defaultMaxRetries": 5, "defaultChecksum": "blake3", "defaultUserAgent": "TestAgent/1.0"},
            "bt": {"dhtEnabled": true, "trackerList": "", "trackerListUrl": "", "pauseUploadWhenLimitReached": false, "uploadLimitBytes": 0, "uploadRatioLimit": 0.0},
            "logging": {"enabled": true, "level": "info", "filePath": ""},
            "aria2Rpc": {"enabled": false, "port": 6800, "secret": null},
            "cdnAcceleration": {"enabled": false, "activeIp": null, "activeSpeedMbps": null, "lastTestAtMs": null, "lastError": null},
            "notifications": {"enabled": true},
            "ioBaseline": {"bufferLimitMb": 1024, "gameModeBufferMb": 128, "gameMode": false, "maxParallelHdd": 4, "gameModeMaxParallel": 1}
        }"#;
    let mut file = fs::File::create(&path).unwrap();
    file.write_all(json.as_bytes()).unwrap();
    drop(file);

    let result = load_settings(&path).unwrap();
    assert_eq!(result.proxy.mode, ProxyMode::Manual);
    assert_eq!(result.proxy.manual_url, "http://proxy:8080");
    assert!(
        result.power.prevent_sleep,
        "a settings.json written before the power section existed must keep the \
         download keep-awake default"
    );
}

#[tokio::test]
async fn test_load_settings_reads_power_section() {
    let dir = tempdir().unwrap();
    let path = dir.path().join("settings.json");
    fs::write(&path, br#"{"power": {"preventSleep": false}}"#).unwrap();

    let result = load_settings(&path).unwrap();
    assert!(!result.power.prevent_sleep);

    // ...and the flag survives a save/load round trip.
    persist_settings(&path, &result).await.unwrap();
    assert!(!load_settings(&path).unwrap().power.prevent_sleep);
}

#[test]
fn test_normalize_keeps_prevent_sleep() {
    let mut settings = AppSettings::default();
    settings.power.prevent_sleep = false;
    assert!(
        !normalize_settings(settings).unwrap().power.prevent_sleep,
        "normalize_settings must carry the power section through unchanged"
    );
}

#[test]
fn test_load_settings_rewrites_legacy_checksum_without_resetting_the_file() {
    for legacy in ["sha1", "xxh3_128"] {
        let dir = tempdir().unwrap();
        let path = dir.path().join("settings.json");
        // A Unix-style "/downloads" is not absolute on Windows, so the
        // normalizer would blank it there; the temp dir is absolute everywhere.
        let download_dir = dir.path().join("downloads");
        let json = serde_json::json!({
            "proxy": {"mode": "manual", "manualUrl": "http://proxy:8080"},
            "download": {
                "defaultDownloadDir": download_dir.to_string_lossy(),
                "defaultMaxRetries": 7,
                "defaultChecksum": legacy,
            },
            "autostart": true,
        });
        fs::write(&path, json.to_string()).unwrap();

        let loaded = load_settings(&path).expect("a legacy checksum must not fail the load");

        assert_eq!(loaded.proxy.mode, ProxyMode::Manual, "legacy={legacy}");
        assert_eq!(loaded.download.default_checksum, ChecksumMode::Blake3);
        assert_eq!(loaded.download.default_max_retries, 7);
        assert_eq!(
            loaded.download.default_download_dir,
            download_dir.to_string_lossy()
        );
        assert!(loaded.autostart);
        assert!(
            !path.with_extension("json.corrupt").exists(),
            "a legacy checksum must not quarantine the file (legacy={legacy})"
        );
    }
}

#[test]
fn test_load_settings_download_section_defaults_missing_fields() {
    let dir = tempdir().unwrap();
    let path = dir.path().join("settings.json");
    fs::write(&path, br#"{"download": {"defaultChecksum": "sha256"}}"#).unwrap();

    let loaded = load_settings(&path).expect("missing download fields must use defaults");

    assert_eq!(loaded.download.default_checksum, ChecksumMode::Sha256);
    assert_eq!(
        loaded.download.default_max_retries,
        DownloadDefaultsSettings::default().default_max_retries
    );
    assert!(
        !path.with_extension("json.corrupt").exists(),
        "a partial download section must not quarantine the file"
    );
}

// -----------------------------------------------------------------------
// load_settings recovery
// -----------------------------------------------------------------------
#[test]
fn test_load_settings_corrupt_json_quarantines_and_uses_defaults() {
    let dir = tempdir().unwrap();
    let path = dir.path().join("settings.json");
    fs::write(&path, b"{ this is not json").unwrap();

    let loaded = load_settings(&path).expect("a corrupt file must not fail the load");

    assert_eq!(loaded.proxy.mode, AppSettings::default().proxy.mode);
    let quarantined = path.with_extension("json.corrupt");
    assert!(
        quarantined.exists(),
        "the unreadable file must be kept for inspection"
    );
    assert!(!path.exists(), "the bad file must be moved out of the way");
}

#[test]
fn test_load_settings_corrupt_json_recovers_the_backup() {
    let dir = tempdir().unwrap();
    let path = dir.path().join("settings.json");
    fs::write(
        path.with_extension("json.bak"),
        br#"{"proxy": {"mode": "manual", "manualUrl": "http://backup:1234"}}"#,
    )
    .unwrap();
    fs::write(&path, b"not json").unwrap();

    let loaded = load_settings(&path).expect("the backup must be used");

    assert_eq!(loaded.proxy.mode, ProxyMode::Manual);
    assert_eq!(loaded.proxy.manual_url, "http://backup:1234");
    assert!(path.with_extension("json.corrupt").exists());
}

// -----------------------------------------------------------------------
// persist_settings roundtrip
// -----------------------------------------------------------------------
#[tokio::test]
async fn test_persist_and_load_roundtrip() {
    let dir = tempdir().unwrap();
    let path = dir.path().join("roundtrip.json");

    let original = AppSettings {
        proxy: ProxySettings {
            mode: ProxyMode::Manual,
            manual_url: "http://test-proxy:9090".into(),
        },
        ..AppSettings::default()
    };

    // Persist
    persist_settings(&path, &original).await.unwrap();

    // Load back
    let loaded = load_settings(&path).unwrap();

    // Compare fields
    assert_eq!(loaded.proxy.mode, original.proxy.mode);
    assert_eq!(loaded.proxy.manual_url, original.proxy.manual_url);
    assert!(path.exists());
}

#[tokio::test]
async fn test_persist_settings_snapshots_the_previous_file() {
    let dir = tempdir().unwrap();
    let path = dir.path().join("settings.json");

    let first = AppSettings {
        proxy: ProxySettings {
            mode: ProxyMode::Manual,
            manual_url: "http://first:1".into(),
        },
        ..AppSettings::default()
    };
    persist_settings(&path, &first).await.unwrap();
    assert!(
        !path.with_extension("json.bak").exists(),
        "the first save has nothing to snapshot"
    );

    let second = AppSettings {
        proxy: ProxySettings {
            mode: ProxyMode::Manual,
            manual_url: "http://second:2".into(),
        },
        ..AppSettings::default()
    };
    persist_settings(&path, &second).await.unwrap();

    let backup = load_settings(&path.with_extension("json.bak")).unwrap();
    assert_eq!(backup.proxy.manual_url, "http://first:1");
    assert_eq!(
        load_settings(&path).unwrap().proxy.manual_url,
        "http://second:2"
    );
}

// -----------------------------------------------------------------------
// normalize_settings full-field clamping
// -----------------------------------------------------------------------
#[test]
fn test_normalize_settings_clamps_all_fields() {
    let settings = AppSettings {
        scheduler: SchedulerSettings {
            traditional: TraditionalSchedulerSettings {
                max_parallel_tasks: 100,
            },
            automatic: AutomaticSchedulerSettings {
                max_parallel_threads: 128,
                max_threads_per_task: 200, // > 32 AND > max_parallel_threads (128)
                ..AutomaticSchedulerSettings::default()
            },
            ..SchedulerSettings::default()
        },
        io_baseline: IoBaselineSettings {
            buffer_limit_mb: 16,        // below 64
            game_mode_buffer_mb: 8192,  // above 4096
            max_parallel_hdd: 32,       // above 16
            game_mode_max_parallel: 10, // above 4
            ..IoBaselineSettings::default()
        },
        download: DownloadDefaultsSettings {
            default_max_retries: 100, // above 20
            ..DownloadDefaultsSettings::default()
        },
        last_setup_step: Some(99),  // above 9
        max_in_memory_downloads: 5, // in the invalid 1–9 range
        ..AppSettings::default()
    };

    let result = normalize_settings(settings).unwrap();

    // Scheduler clamps
    assert_eq!(result.scheduler.traditional.max_parallel_tasks, 32);
    assert_eq!(result.scheduler.automatic.max_parallel_threads, 64);
    // 200.clamp(1, 32) = 32, .min(64) = 32
    assert_eq!(result.scheduler.automatic.max_threads_per_task, 32);

    // IO baseline clamps
    assert_eq!(result.io_baseline.buffer_limit_mb, 64);
    assert_eq!(result.io_baseline.game_mode_buffer_mb, 4096);
    assert_eq!(result.io_baseline.max_parallel_hdd, 16);
    assert_eq!(result.io_baseline.game_mode_max_parallel, 4);

    // Download defaults clamp
    assert_eq!(result.download.default_max_retries, 20);

    // last_setup_step clamp
    assert_eq!(result.last_setup_step, Some(9));

    // max_in_memory_downloads: 5 in 1–9 → clamped to 10
    assert_eq!(result.max_in_memory_downloads, 10);
}

#[test]
fn test_normalize_settings_clamps_io_opposite_ends() {
    // Test buffer_limit_mb above 32768 and game_mode_buffer_mb below 16
    let settings = AppSettings {
        io_baseline: IoBaselineSettings {
            buffer_limit_mb: 65536, // above 32768
            game_mode_buffer_mb: 1, // below 16
            ..IoBaselineSettings::default()
        },
        ..AppSettings::default()
    };
    let result = normalize_settings(settings).unwrap();
    assert_eq!(result.io_baseline.buffer_limit_mb, 32768);
    assert_eq!(result.io_baseline.game_mode_buffer_mb, 16);
}

#[test]
fn test_normalize_settings_max_in_memory_edge_cases() {
    // 0 → stays 0 (unlimited / no eviction)
    let settings = AppSettings {
        max_in_memory_downloads: 0,
        ..AppSettings::default()
    };
    let result = normalize_settings(settings).unwrap();
    assert_eq!(result.max_in_memory_downloads, 0);

    // very high → clamped to 10000
    let settings = AppSettings {
        max_in_memory_downloads: 50000,
        ..AppSettings::default()
    };
    let result = normalize_settings(settings).unwrap();
    assert_eq!(result.max_in_memory_downloads, 10000);
}

#[test]
fn test_normalize_settings_last_setup_step_none_preserved() {
    let settings = AppSettings {
        last_setup_step: None,
        ..AppSettings::default()
    };
    let result = normalize_settings(settings).unwrap();
    assert_eq!(result.last_setup_step, None);
}

#[test]
fn test_normalize_url_rewrite_drops_empty_and_renumbers() {
    let settings = UrlRewriteSettings {
        enabled: true,
        rules: vec![
            UrlRewriteRule {
                id: "".into(),
                name: " Valid Rule ".into(),
                enabled: true,
                match_type: MatchType::Prefix,
                pattern: " https://valid.com ".into(),
                replacement_mode: ReplacementMode::PrefixProxy,
                targets: vec![
                    RewriteTarget {
                        url_template: "   ".into(),
                        enabled: true,
                        order: 10,
                    },
                    RewriteTarget {
                        url_template: " https://target.com ".into(),
                        enabled: true,
                        order: 20,
                    },
                ],
                encode_url: false,
                fallback_to_original: true,
                order: 5,
            },
            UrlRewriteRule {
                id: "empty_pattern".into(),
                name: "Drop Me".into(),
                enabled: true,
                match_type: MatchType::Prefix,
                pattern: "   ".into(),
                targets: vec![],
                replacement_mode: ReplacementMode::PrefixProxy,
                encode_url: false,
                fallback_to_original: true,
                order: 6,
            },
        ],
    };
    let normalized = normalize_url_rewrite_settings(settings);
    assert_eq!(normalized.rules.len(), 1);
    let rule = &normalized.rules[0];
    assert!(!rule.id.is_empty());
    assert_eq!(rule.name, "Valid Rule");
    assert_eq!(rule.pattern, "https://valid.com");
    assert_eq!(rule.order, 0);
    assert_eq!(rule.targets.len(), 1);
    assert_eq!(rule.targets[0].url_template, "https://target.com");
    assert_eq!(rule.targets[0].order, 0);
}

#[test]
fn test_bt_lightweight_mode_defaults_off_for_legacy_json() {
    // A settings.json written before the field existed must still deserialize,
    // and must keep the previous always-on engine behaviour.
    let mut value = serde_json::to_value(BtSettings::default()).unwrap();
    value
        .as_object_mut()
        .expect("BtSettings serializes to an object")
        .remove("lightweightMode");

    let bt: BtSettings = serde_json::from_value(value).unwrap();
    assert!(!bt.lightweight_mode);
}

#[test]
fn test_bt_lightweight_mode_round_trips() {
    let bt = BtSettings {
        lightweight_mode: true,
        ..BtSettings::default()
    };
    let json = serde_json::to_string(&bt).unwrap();
    let restored: BtSettings = serde_json::from_str(&json).unwrap();
    assert!(restored.lightweight_mode);
}

// -----------------------------------------------------------------------
// Aria2 RPC bind / CORS / shutdown settings
// -----------------------------------------------------------------------

/// A `settings.json` written before `listenAddress` / `allowAnyOrigin` /
/// `exitOnShutdown` existed must still load, with the safe defaults: loopback,
/// no wildcard origin, and no process exit on `aria2.shutdown`.
#[test]
fn aria2_legacy_json_defaults_the_new_bind_fields() {
    let rpc: crate::types::Aria2RpcSettings = serde_json::from_value(serde_json::json!({
        "enabled": true,
        "port": 6800
    }))
    .expect("legacy aria2 settings must deserialize");

    assert_eq!(rpc.listen_address, "127.0.0.1");
    assert!(!rpc.allow_any_origin);
    assert!(!rpc.exit_on_shutdown);
}

/// A hand-edited address that can never be a host must be replaced by loopback
/// instead of failing the bind later; a real LAN address survives.
#[test]
fn normalize_aria2_listen_address_falls_back_to_loopback() {
    for invalid in ["   ", "http://0.0.0.0", "0.0.0.0:6800"] {
        let mut settings = AppSettings::default();
        settings.aria2_rpc.listen_address = invalid.to_string();
        assert_eq!(
            normalize_settings(settings)
                .unwrap()
                .aria2_rpc
                .listen_address,
            "127.0.0.1",
            "{invalid:?} must fall back to loopback"
        );
    }

    // A valid address survives, including surrounding whitespace from a
    // hand-edit (a trailing newline in a JSON string, for example).
    for valid in [" 0.0.0.0 ", "0.0.0.0\n", "::1", "nas.lan"] {
        let mut settings = AppSettings::default();
        settings.aria2_rpc.listen_address = valid.to_string();
        assert_eq!(
            normalize_settings(settings)
                .unwrap()
                .aria2_rpc
                .listen_address,
            valid.trim(),
            "{valid:?} must survive normalization"
        );
    }
}

/// Empty CORS entries are dropped so the server does not warn about a blank
/// origin that a hand-edit left behind.
#[test]
fn normalize_aria2_cors_origins_trims_and_drops_blanks() {
    let mut settings = AppSettings::default();
    settings.aria2_rpc.cors_allowed_origins = vec!["  http://app.example  ".into(), "   ".into()];
    assert_eq!(
        normalize_settings(settings)
            .unwrap()
            .aria2_rpc
            .cors_allowed_origins,
        vec!["http://app.example".to_string()]
    );
}

// -----------------------------------------------------------------------
// normalize_user_agent
// -----------------------------------------------------------------------
#[test]
fn normalize_user_agent_empty_returns_default() {
    let ua = normalize_user_agent("").unwrap();
    assert_eq!(ua, default_http_user_agent());
}

#[test]
fn normalize_user_agent_whitespace_only_returns_default() {
    let ua = normalize_user_agent("   \t  \n  ").unwrap();
    assert_eq!(ua, default_http_user_agent());
}

#[test]
fn normalize_user_agent_valid_short_returns_trimmed() {
    let ua = normalize_user_agent("MyAgent/1.0").unwrap();
    assert_eq!(ua, "MyAgent/1.0");
}

#[test]
fn normalize_user_agent_leading_trailing_whitespace_trimmed() {
    let ua = normalize_user_agent("  CustomAgent/2.0  ").unwrap();
    assert_eq!(ua, "CustomAgent/2.0");
}

#[test]
fn normalize_user_agent_exactly_512_chars_ok() {
    let input = "A".repeat(512);
    let ua = normalize_user_agent(&input).unwrap();
    assert_eq!(ua.len(), 512);
    assert_eq!(ua, input);
}

#[test]
fn normalize_user_agent_over_512_chars_err() {
    let input = "A".repeat(513);
    let err = normalize_user_agent(&input).unwrap_err();
    assert!(matches!(err, DownloadError::InvalidResponse(_)));
}

#[test]
fn normalize_user_agent_invalid_header_chars_err() {
    // Null byte is not valid in an HTTP header value
    let input = "MyAgent\0/1.0";
    let err = normalize_user_agent(input).unwrap_err();
    assert!(matches!(err, DownloadError::InvalidResponse(_)));
}

#[test]
fn normalize_user_agent_newline_in_value_err() {
    // Newline is not valid in an HTTP header value
    let input = "MyAgent\n/1.0";
    let err = normalize_user_agent(input).unwrap_err();
    assert!(matches!(err, DownloadError::InvalidResponse(_)));
}

// -----------------------------------------------------------------------
// BBR + PCC expert settings & downstream bandwidth cap
// -----------------------------------------------------------------------
#[test]
fn normalize_expert_bbr_pcc_clamps_and_handles_non_finite() {
    let input = ExpertSchedulerSettings {
        bbr_target_utilization: f64::NAN,
        pcc_utility_cost_per_thread: f64::INFINITY,
        bbr_settling_secs: 0,
        bbr_cruise_reprobe_secs: 999,
        bbr_drain_stable_secs: 1,
        ..ExpertSchedulerSettings::default()
    };
    let normalized = normalize_expert_settings(input);
    assert!((normalized.bbr_target_utilization - 0.90).abs() < 1e-9);
    assert!((normalized.pcc_utility_cost_per_thread - 0.03).abs() < 1e-9);
    assert_eq!(normalized.bbr_settling_secs, 1);
    assert_eq!(normalized.bbr_cruise_reprobe_secs, 300);
    assert_eq!(normalized.bbr_drain_stable_secs, 2);

    let clamped = normalize_expert_settings(ExpertSchedulerSettings {
        bbr_target_utilization: 1.5,
        pcc_utility_cost_per_thread: 0.0001,
        bbr_settling_secs: 99,
        bbr_cruise_reprobe_secs: 1,
        bbr_drain_stable_secs: 120,
        ..ExpertSchedulerSettings::default()
    });
    assert!((clamped.bbr_target_utilization - 0.99).abs() < 1e-9);
    assert!((clamped.pcc_utility_cost_per_thread - 0.005).abs() < 1e-9);
    assert_eq!(clamped.bbr_settling_secs, 30);
    assert_eq!(clamped.bbr_cruise_reprobe_secs, 5);
    assert_eq!(clamped.bbr_drain_stable_secs, 60);
}

#[test]
fn normalize_settings_preserves_downstream_bandwidth_bps() {
    let mut input = AppSettings::default();
    input.scheduler.automatic.downstream_bandwidth_bps = 125_000_000;
    let out = normalize_settings(input).unwrap();
    assert_eq!(
        out.scheduler.automatic.downstream_bandwidth_bps,
        125_000_000
    );
}

proptest! {
    #[test]
    fn normalize_expert_settings_is_idempotent_and_bounded(
        tick_ms in any::<u64>(),
        max_conn in any::<usize>(),
        target in prop_oneof![any::<f64>(), Just(f64::NAN), Just(f64::INFINITY), Just(f64::NEG_INFINITY)],
        cost in prop_oneof![any::<f64>(), Just(f64::NAN), Just(f64::INFINITY), Just(f64::NEG_INFINITY)],
        settle in any::<u64>(),
        reprobe in any::<u64>(),
        drain in any::<u64>(),
        raw_min in any::<usize>(),
        raw_max in 1usize..=64,
    ) {
        let input = ExpertSchedulerSettings {
            scheduler_tick_ms: tick_ms,
            max_connections_per_host: max_conn,
            bbr_target_utilization: target,
            pcc_utility_cost_per_thread: cost,
            bbr_settling_secs: settle,
            bbr_cruise_reprobe_secs: reprobe,
            bbr_drain_stable_secs: drain,
            ..ExpertSchedulerSettings::default()
        };
        let norm1 = normalize_expert_settings(input);
        let norm2 = normalize_expert_settings(norm1.clone());
        prop_assert_eq!(&norm1, &norm2);

        prop_assert!((0.50..=0.99).contains(&norm1.bbr_target_utilization));
        prop_assert!((0.005..=0.25).contains(&norm1.pcc_utility_cost_per_thread));
        prop_assert!((1..=30).contains(&norm1.bbr_settling_secs));
        prop_assert!((5..=300).contains(&norm1.bbr_cruise_reprobe_secs));
        prop_assert!((2..=60).contains(&norm1.bbr_drain_stable_secs));

        let min_t = normalize_min_threads(raw_min, raw_max);
        prop_assert!(min_t >= 1 && min_t <= raw_max);
    }
}
