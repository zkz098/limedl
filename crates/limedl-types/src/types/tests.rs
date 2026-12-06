use super::*;
use crate::error::DownloadError;

#[test]
fn test_cdn_settings_round_trip() {
    let original = CdnAccelerationSettings {
        enabled: true,
        provider: "cloudflare".into(),
        custom_test_url: None,
        custom_cidrs: None,
        active_ip: Some("192.168.1.100".into()),
        active_speed_mbps: Some(45.5),
        last_test_at_ms: Some(1700000000000),
        last_error: Some("timeout".into()),
    };
    let json = serde_json::to_string(&original).unwrap();
    let deserialized: CdnAccelerationSettings = serde_json::from_str(&json).unwrap();
    assert_eq!(original, deserialized);
}

#[test]
fn test_cdn_settings_defaults() {
    let json = "{}";
    let settings: CdnAccelerationSettings = serde_json::from_str(json).unwrap();
    assert!(!settings.enabled);
    assert!(settings.provider.is_empty());
    assert!(settings.custom_test_url.is_none());
    assert!(settings.custom_cidrs.is_none());
    assert!(settings.active_ip.is_none());
    assert!(settings.active_speed_mbps.is_none());
    assert!(settings.last_test_at_ms.is_none());
    assert!(settings.last_error.is_none());
}

#[test]
fn test_app_settings_backward_compat() {
    let json = r#"{
        "appearance": {"themeColor": "lime", "backgroundOpacity": "default", "colorMode": "system", "showDetailInfo": true, "sortKey": "added_at", "sortDirection": "desc", "compactView": false, "visibleColumns": ["file", "size", "downloaded", "status", "progress", "speed", "eta"]},
        "proxy": {"mode": "system", "manualUrl": ""},
        "scheduler": {"mode": "traditional", "traditional": {"maxParallelTasks": 3}, "automatic": {"maxParallelThreads": 8, "maxThreadsPerTask": 4, "minThreadsPerTask": 1, "adaptiveProfile": "conservative"}},
        "download": {"defaultDownloadDir": "", "defaultMaxRetries": 3, "defaultChecksum": "blake3", "defaultUserAgent": ""},
        "bt": {"pauseUploadWhenLimitReached": false, "uploadLimitBytes": 0, "uploadRatioLimit": 0, "dhtEnabled": true, "trackerList": "", "trackerListUrl": ""},
        "networkLearning": {"deviceMode": "fixed", "currentSceneId": "", "scenes": []},
        "logging": {"enabled": false, "level": "info", "filePath": ""},
        "aria2Rpc": {"enabled": false, "port": 6800, "secret": null}
    }"#;
    let settings: AppSettings = serde_json::from_str(json).unwrap();
    assert!(!settings.cdn_acceleration.enabled);
}

/// A settings file written before per-client tokens existed must load as the
/// legacy single-secret mode, and per-client mode must round-trip through JSON
/// with camelCase keys.
#[test]
fn test_aria2_auth_mode_backward_compat_and_round_trip() {
    let legacy: AppSettings =
        serde_json::from_str(r#"{"aria2Rpc": {"enabled": true, "port": 6800, "secret": "abc"}}"#)
            .unwrap();
    assert_eq!(legacy.aria2_rpc.auth_mode, Aria2AuthMode::Single);
    assert!(legacy.aria2_rpc.clients.is_empty());

    let per_client = AppSettings {
        aria2_rpc: Aria2RpcSettings {
            enabled: true,
            port: 6800,
            secret: None,
            auth_mode: Aria2AuthMode::PerClient,
            clients: vec![Aria2Client {
                id: "a".into(),
                name: "AriaNg".into(),
                token_hash: "$argon2id$v=19$m=19456,t=2,p=1$c2FsdA$aGFzaA".into(),
                created_at_ms: 42,
            }],
            cors_allowed_origins: vec!["http://localhost".into()],
            listen_address: "127.0.0.1".into(),
            allow_any_origin: false,
            exit_on_shutdown: false,
        },
        ..AppSettings::default()
    };
    let json = serde_json::to_string(&per_client).unwrap();
    let decoded: AppSettings = serde_json::from_str(&json).unwrap();
    assert_eq!(decoded.aria2_rpc, per_client.aria2_rpc);
    assert_eq!(decoded.aria2_rpc.auth_mode, Aria2AuthMode::PerClient);
    assert!(json.contains("\"authMode\":\"per_client\""));
    assert!(json.contains("\"tokenHash\""));
}

#[test]
fn test_settings_round_trip_with_cdn() {
    let original = AppSettings {
        cdn_acceleration: CdnAccelerationSettings {
            enabled: true,
            provider: "fastly".into(),
            custom_test_url: None,
            custom_cidrs: None,
            active_ip: Some("10.0.0.1".into()),
            active_speed_mbps: Some(88.3),
            last_test_at_ms: Some(1700000000000),
            last_error: None,
        },
        ..AppSettings::default()
    };
    let json = serde_json::to_string(&original).unwrap();
    let deserialized: AppSettings = serde_json::from_str(&json).unwrap();
    assert_eq!(original.cdn_acceleration, deserialized.cdn_acceleration);
    assert!(deserialized.cdn_acceleration.enabled);
    assert_eq!(
        deserialized.cdn_acceleration.active_ip.as_deref(),
        Some("10.0.0.1")
    );
    assert_eq!(deserialized.cdn_acceleration.active_speed_mbps, Some(88.3));
}

// ── TaskId wire-string parsing ─────────────────────────────────────

#[test]
fn task_id_http_wire_round_trip() {
    let uuid = uuid::Uuid::new_v4();
    let original = TaskId::Http(uuid);
    assert_eq!(
        TaskId::from_wire_string(&original.raw_id()).unwrap(),
        original
    );
    let prefixed = format!("http:{}", original.raw_id());
    assert_eq!(TaskId::from_wire_string(&prefixed).unwrap(), original);
    assert_eq!(original.to_string(), uuid.to_string());
}

#[cfg(feature = "bt")]
#[test]
fn task_id_bt_wire_round_trip() {
    let hash = super::InfoHash::from([0xab; 20]);
    let original = TaskId::Bt(hash);
    let prefixed = format!("bt:{}", original.raw_id());
    assert_eq!(TaskId::from_wire_string(&prefixed).unwrap(), original);
    assert_eq!(
        original.raw_id(),
        "abababababababababababababababababababab"
    );
}

#[cfg(feature = "bt")]
#[test]
fn info_hash_hex_round_trips_through_from_hex() {
    let hex = "0123456789abcdef0123456789abcdef01234567";
    let hash = super::InfoHash::from_hex(hex).expect("valid hex");
    assert_eq!(hash.to_hex(), hex);
    assert_eq!(hash.to_string(), hex);
    assert_eq!(format!("{hash:?}"), format!("InfoHash({hex})"));
    assert_eq!(hash.as_bytes().len(), 20);
}

#[cfg(feature = "bt")]
#[test]
fn info_hash_from_hex_accepts_uppercase_and_rejects_malformed() {
    // `Id20::from_hex` accepted uppercase through `hex::decode`; the ids users
    // paste out of a browser or a .torrent name must keep working.
    let upper = "0123456789ABCDEF0123456789ABCDEF01234567";
    assert_eq!(
        super::InfoHash::from_hex(upper).expect("uppercase hex"),
        super::InfoHash::from_hex(&upper.to_lowercase()).expect("lowercase hex")
    );

    for bad in [
        "",
        "0123",
        // 39 and 41 characters
        "0123456789abcdef0123456789abcdef0123456",
        "0123456789abcdef0123456789abcdef012345678",
        // 40 characters but not hex
        "zzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzz",
        // 40 hex characters with an inner space
        "0123456789abcdef0123456789abcdef01234 67",
    ] {
        assert!(
            super::InfoHash::from_hex(bad).is_err(),
            "expected {bad:?} to be rejected"
        );
    }
}

#[cfg(feature = "bt")]
#[test]
fn info_hash_zero_is_all_zeros_and_body_bytes_are_preserved() {
    assert_eq!(super::InfoHash::ZERO.to_hex(), "0".repeat(40));
    let bytes: [u8; 20] = std::array::from_fn(|i| i as u8);
    let hash = super::InfoHash::from(bytes);
    assert_eq!(*hash.as_bytes(), bytes);
    assert_eq!(super::InfoHash::from_bytes(bytes), hash);
    // The wire id is the hex of the same bytes, so a round trip through the
    // string form must not permute anything.
    assert_eq!(
        super::InfoHash::from_hex(&hash.to_hex())
            .unwrap()
            .as_bytes(),
        &bytes
    );
}

#[cfg(feature = "bt")]
#[test]
fn task_id_bt_rejects_non_hex_suffix() {
    assert!(TaskId::from_wire_string("bt:not-a-hash").is_err());
    // A 40-character non-hex string is not a BT id and not a UUID.
    assert!(TaskId::from_wire_string("bt:zzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzz").is_err());
}

#[test]
fn task_id_from_wire_string_accepts_bare_uuid() {
    let uuid_str = "550e8400-e29b-41d4-a716-446655440000";
    assert_eq!(
        TaskId::from_wire_string(uuid_str).unwrap(),
        TaskId::Http(uuid::Uuid::parse_str(uuid_str).unwrap())
    );
}

#[test]
fn task_id_from_wire_string_rejects_malformed() {
    assert!(TaskId::from_wire_string("http:not-a-uuid").is_err());
    assert!(TaskId::from_wire_string("not a task id").is_err());
}

// ── classify_kind ──────────────────────────────────────────────────

#[cfg(feature = "bt")]
#[test]
fn classify_kind_explicit_kind_wins() {
    let req = StartDownloadRequest {
        kind: Some(TaskKind::Bt),
        url: "https://example.com/file.zip".into(),
        ..StartDownloadRequest::default()
    };
    assert_eq!(req.classify_kind().unwrap(), TaskKind::Bt);
}

#[cfg(feature = "bt")]
#[test]
fn classify_kind_magnet_link() {
    let req = StartDownloadRequest {
        kind: None,
        url: "magnet:?xt=urn:btih:abcdef0123456789abcdef0123456789abcdef01".into(),
        ..StartDownloadRequest::default()
    };
    assert_eq!(req.classify_kind().unwrap(), TaskKind::Bt);
}

#[cfg(feature = "bt")]
#[test]
fn classify_kind_torrent_url_suffix() {
    let req = StartDownloadRequest {
        kind: None,
        url: "https://example.com/file.torrent".into(),
        ..StartDownloadRequest::default()
    };
    assert_eq!(req.classify_kind().unwrap(), TaskKind::Bt);
}

#[cfg(feature = "bt")]
#[test]
fn classify_kind_torrent_extension_checks_path() {
    let req = StartDownloadRequest {
        kind: None,
        url: "/some/path/debian-12.torrent".into(),
        ..StartDownloadRequest::default()
    };
    assert_eq!(req.classify_kind().unwrap(), TaskKind::Bt);
}

#[test]
fn classify_kind_http_url() {
    let req = StartDownloadRequest {
        kind: None,
        url: "https://cdn.example.com/file.zip".into(),
        ..StartDownloadRequest::default()
    };
    assert_eq!(req.classify_kind().unwrap(), TaskKind::Http);
}

#[test]
fn classify_kind_unknown_scheme_returns_error() {
    let req = StartDownloadRequest {
        kind: None,
        url: "ftp://example.com/file.zip".into(),
        ..StartDownloadRequest::default()
    };
    let result = req.classify_kind();
    assert!(matches!(result, Err(DownloadError::UnsupportedScheme)));
}

/// The RPC endpoint is unauthenticated while `secret` is empty, so a fresh
/// install must not expose it until the user opts in. An explicit
/// `"enabled": true` in an existing settings file still wins (see the
/// backward-compat tests above).
#[test]
fn aria2_rpc_is_disabled_by_default() {
    assert!(!Aria2RpcSettings::default().enabled);

    // Absent keys fall back to the same safe default when deserializing.
    let parsed: AppSettings = serde_json::from_str(r#"{"aria2Rpc": {}}"#).unwrap();
    assert!(!parsed.aria2_rpc.enabled);
}

#[test]
fn task_id_wire_id_roundtrips_and_summary_exposes_protocol_metrics() {
    let uuid = uuid::Uuid::from_u128(42);
    let http_id = TaskId::Http(uuid);
    assert_eq!(http_id.wire_id(), format!("http:{uuid}"));
    assert_eq!(
        TaskId::from_wire_string(&http_id.wire_id()).unwrap(),
        http_id
    );

    let summary = DownloadSummary {
        id: http_id.wire_id(),
        kind: TaskKind::Http,
        state: DownloadState::Downloading,
        url: "https://example.com/a.bin".into(),
        file_name: "a.bin".into(),
        destination_path: "/tmp/a.bin".into(),
        total_bytes: Some(1024),
        downloaded_bytes: 512,
        connection_count: 4,
        thread_mode: ThreadMode::Adaptive,
        requested_thread_count: Some(8),
        desired_thread_count: Some(4),
        allocated_thread_count: Some(4),
        adaptive_profile: Some(AdaptiveProfile::Balanced),
        thread_note: None,
        speed_bytes_per_second: Some(1024.0),
        eta_seconds: Some(1),
        uploaded_bytes: None,
        upload_speed_bytes_per_second: None,
        peer_count: None,
        upload_status: None,
        info_hash: None,
        expected_checksum: Some("abc".into()),
        error: None,
        cdn_accelerated: true,
        cdn_node_ip: Some("198.51.100.1".into()),
        created_at_ms: 1,
        priority: Priority::High,
        seed_count: None,
        leech_count: None,
        download_limit_bps: None,
        upload_limit_bps: None,
        mirror_url: Some("https://mirror.example.com/a.bin".into()),
    };
    assert_eq!(summary.task_id().unwrap(), http_id);
    match summary.protocol_metrics() {
        ProtocolMetrics::Http(http) => {
            assert_eq!(http.thread_mode, ThreadMode::Adaptive);
            assert_eq!(http.allocated_thread_count, Some(4));
            assert!(http.cdn_accelerated);
            assert_eq!(http.cdn_node_ip, Some("198.51.100.1"));
            assert_eq!(http.expected_checksum, Some("abc"));
            assert_eq!(http.mirror_url, Some("https://mirror.example.com/a.bin"));
        }
        #[cfg(feature = "bt")]
        ProtocolMetrics::Bt(_) => panic!("expected Http metrics"),
    }
}

#[cfg(feature = "bt")]
#[test]
fn bt_task_id_wire_id_and_protocol_metrics_roundtrip() {
    let hash = InfoHash::from_hex(&"ab".repeat(20)).unwrap();
    let bt_id = TaskId::Bt(hash);
    assert_eq!(bt_id.wire_id(), format!("bt:{}", "ab".repeat(20)));
    assert_eq!(TaskId::from_wire_string(&bt_id.wire_id()).unwrap(), bt_id);

    let summary = DownloadSummary {
        id: bt_id.wire_id(),
        kind: TaskKind::Bt,
        state: DownloadState::Downloading,
        url: "magnet:?xt=urn:btih:abab".into(),
        file_name: "iso".into(),
        destination_path: "/tmp/iso".into(),
        total_bytes: Some(2048),
        downloaded_bytes: 1024,
        connection_count: 5,
        thread_mode: ThreadMode::Fixed,
        requested_thread_count: None,
        desired_thread_count: None,
        allocated_thread_count: None,
        adaptive_profile: None,
        thread_note: None,
        speed_bytes_per_second: Some(500.0),
        eta_seconds: Some(2),
        uploaded_bytes: Some(256),
        upload_speed_bytes_per_second: Some(128.0),
        peer_count: Some(5),
        upload_status: Some(BtUploadStatus::Uploading),
        info_hash: Some("ab".repeat(20)),
        expected_checksum: None,
        error: None,
        cdn_accelerated: false,
        cdn_node_ip: None,
        created_at_ms: 2,
        priority: Priority::Normal,
        seed_count: Some(3),
        leech_count: Some(2),
        download_limit_bps: Some(1000),
        upload_limit_bps: Some(500),
        mirror_url: None,
    };
    assert_eq!(summary.task_id().unwrap(), bt_id);
    match summary.protocol_metrics() {
        ProtocolMetrics::Bt(bt) => {
            assert_eq!(bt.peer_count, Some(5));
            assert_eq!(bt.seed_count, Some(3));
            assert_eq!(bt.leech_count, Some(2));
            assert_eq!(bt.uploaded_bytes, Some(256));
            assert_eq!(bt.upload_limit_bps, Some(500));
        }
        ProtocolMetrics::Http(_) => panic!("expected Bt metrics"),
    }
}
