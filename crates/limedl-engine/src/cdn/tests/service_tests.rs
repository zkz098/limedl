//! Task 3: CdnService::monitor_test EventBus event flow invariant.
//!
//! Contract: `CdnService::monitor_test` publishes `DownloadEvent::CdnProgress`
//! during testing and `DownloadEvent::CdnComplete` when the test finishes
//! (either Ready or Error). This was migrated from per-shell direct event
//! emission to an EventBus-driven path in Stage 9.
//!
//! The test sets up a real CdnAccelerator + CdnService, starts a test via
//! `start_test` (which spawns a background task that sets phase to
//! FetchingRanges), then immediately drives the accelerator to Ready via
//! `apply_ip` so that `monitor_test` observes the transition and emits
//! both progress and completion events.
//!
//! Even if the background task eventually fails (no network), `monitor_test`
//! has already returned with the Ready outcome before that happens, so the
//! test is deterministic and fast.

use std::net::{IpAddr, Ipv4Addr};
use std::sync::Arc;
use std::time::Duration;

use tokio_util::sync::CancellationToken;

use crate::cdn::accelerator::{AccelState, CdnAccelerator};
use crate::cdn::ip_ranges::CdnIpCache;
use crate::cdn::provider::{CdnProvider, CdnProviderKind};
use crate::cdn::service::CdnService;
use crate::cdn::speed_test::{
    CdnSpeedTestRunner, CdnTestPhase, DefaultNodeResult, ProgressFn, SpeedTestConfig,
    SpeedTestResult,
};
use crate::event_bus::{DownloadEvent, EventBus};
use crate::types::AppSettings;

type TestResult = std::result::Result<(), Box<dyn std::error::Error + Send + Sync>>;

/// Offline test provider whose `fetch_ip_ranges` stays pending until cancelled,
/// keeping `CdnAccelerator` deterministically in `FetchingRanges` with zero
/// external network I/O.
struct PendingTestProvider;

#[async_trait::async_trait]
impl CdnProvider for PendingTestProvider {
    fn kind(&self) -> CdnProviderKind {
        CdnProviderKind::Custom
    }

    fn name(&self) -> &str {
        "PendingTest"
    }

    fn default_test_url(&self) -> &str {
        "http://127.0.0.1:9/test"
    }

    fn fallback_ipv4_cidrs(&self) -> &'static [&'static str] {
        &[]
    }

    fn fallback_ipv6_cidrs(&self) -> &'static [&'static str] {
        &[]
    }

    async fn fetch_ip_ranges(&self, cancel: CancellationToken) -> CdnIpCache {
        cancel.cancelled().await;
        self.fallback_cache()
    }
}

// ---------------------------------------------------------------------------
// Test: monitor_test emits CdnProgress + CdnComplete when test finishes Ready
// ---------------------------------------------------------------------------
#[tokio::test]
async fn monitor_test_emits_progress_and_complete_ready() -> TestResult {
    let event_bus = Arc::new(EventBus::new(1024));
    let mut rx = event_bus.subscribe();

    let cdn = Arc::new(CdnService::from_accelerator(Arc::new(
        CdnAccelerator::with_provider(Arc::new(PendingTestProvider)),
    )));

    // Phase 1: start a CDN test — this sets state → Testing and spawns a
    // background task that immediately sets phase → FetchingRanges + (0,0)
    // and waits on cancellation without touching the network.
    cdn.start_test(AppSettings::default()).await?;
    assert_eq!(cdn.status().await, AccelState::Testing);

    // Yield so the spawned background task runs and sets phase.
    tokio::task::yield_now().await;

    // Phase 2: subscribe and spawn the monitoring loop in background.
    let monitor_cdn = Arc::clone(&cdn);
    let monitor_eb = Arc::clone(&event_bus);
    let monitor_handle = tokio::spawn(async move { monitor_cdn.monitor_test(monitor_eb).await });

    // Phase 3: wait for monitor_test's first event to decide when to apply_ip.
    // If we receive CdnProgress: monitor_test observed Testing — drive to Ready.
    // If we receive CdnComplete first: background finished early — accept that.
    //
    // Using a separate subscriber avoids consuming events from the main `rx`.
    let mut signal_rx = event_bus.subscribe();
    let deadline = tokio::time::sleep(Duration::from_secs(15));
    tokio::pin!(deadline);
    let ip = IpAddr::V4(Ipv4Addr::new(127, 0, 0, 1));
    let settings = AppSettings::default();
    let mut applied_ip = false;
    let mut early_complete: Option<(String, Option<String>, Option<f64>)> = None;

    loop {
        tokio::select! {
            result = signal_rx.recv() => {
                match result? {
                    DownloadEvent::CdnProgress { .. } => {
                        // monitor_test observed Testing — drive to Ready now.
                        cdn.apply_ip(ip, 50.0, &settings).await?;
                        assert_eq!(cdn.status().await, AccelState::Ready);
                        applied_ip = true;
                        break;
                    }
                    DownloadEvent::CdnComplete { state, active_ip, active_speed_mbps } => {
                        // Background completed before we could apply_ip.
                        early_complete = Some((state, active_ip, active_speed_mbps));
                        break;
                    }
                    _ => {}
                }
            }
            _ = &mut deadline => {
                break;
            }
        }
    }

    // Phase 4: collect events and verify expectations.
    let mut got_progress = false;
    let mut got_complete = false;

    match early_complete {
        Some((state, _, _)) => {
            // Background finished early — monitor_test emitted CdnComplete without
            // progress. Verify the completion event properties.
            got_complete = true;
            assert!(
                state == "Ready" || state.starts_with("Error:"),
                "CdnComplete state must be 'Ready' or 'Error: ...', got: {state}"
            );
            // In this path the background task drove the transition, so the IP/speed
            // values belong to the background's result, not our apply_ip call.
            // Apply our own IP now for the final monitor_handle assertion.
            cdn.apply_ip(ip, 50.0, &settings).await?;
        }
        None => {
            // We got CdnProgress and called apply_ip. Now wait for CdnComplete
            // from the main subscriber.
            got_progress = true;

            let deadline = tokio::time::sleep(Duration::from_secs(10));
            tokio::pin!(deadline);

            loop {
                tokio::select! {
                    result = rx.recv() => {
                        match result? {
                            DownloadEvent::CdnProgress { phase, current, total } => {
                                // phase must be one of the known phase strings
                                assert!(
                                    phase == "fetchingRanges"
                                        || phase == "screening"
                                        || phase == "measuringThroughput",
                                    "unexpected phase: {phase}"
                                );
                                // progress values are non-negative
                                assert!(
                                    current <= total,
                                    "progress current ({current}) must not exceed total ({total})"
                                );
                            }
                            DownloadEvent::CdnComplete { state, active_ip, active_speed_mbps } => {
                                got_complete = true;
                                assert!(
                                    state == "Ready" || state.starts_with("Error:"),
                                    "CdnComplete state must be 'Ready' or 'Error: ...', got: {state}"
                                );
                                if state == "Ready" {
                                    assert!(active_ip.is_some());
                                    assert!(active_speed_mbps.is_some());
                                }
                                break;
                            }
                            _ => {}
                        }
                    }
                    _ = &mut deadline => {
                        break;
                    }
                }
            }
        }
    }

    if applied_ip {
        assert!(
            got_progress,
            "monitor_test must emit at least one CdnProgress event when apply_ip is used"
        );
    }
    assert!(got_complete, "monitor_test must emit a CdnComplete event");

    // Await the monitor handle to ensure no panics in background.
    let outcome = monitor_handle.await?;
    assert_eq!(outcome.state, AccelState::Ready);
    // If we applied our IP before monitor_test returned, verify it matches.
    // When background finished early (early_complete path), monitor_test
    // returned before our apply_ip call, so the outcome carries the
    // background task's result (a real Cloudflare IP), not our 127.0.0.1.
    if applied_ip {
        assert!(outcome.active_ip.is_some());
        assert!(outcome.active_speed_mbps.is_some());
    }

    cdn.cancel_test();
    Ok(())
}

// ---------------------------------------------------------------------------
// Test: monitor_test handles error state correctly
// ---------------------------------------------------------------------------
#[tokio::test]
async fn monitor_test_emits_complete_on_error() -> TestResult {
    let event_bus = Arc::new(EventBus::new(1024));
    let mut rx = event_bus.subscribe();

    let cdn = Arc::new(CdnService::new());

    // Configure an offline custom provider with empty CIDRs so `start_test`
    // transitions deterministically to `AccelState::Error("no Custom IPs available")`
    // without touching any external network endpoints.
    let mut settings = AppSettings::default();
    settings.cdn_acceleration.provider = "custom".to_string();
    settings.cdn_acceleration.custom_cidrs = Some(String::new());
    settings.cdn_acceleration.custom_test_url = Some("http://127.0.0.1:9/test".to_string());

    cdn.start_test(settings).await?;
    assert_eq!(cdn.status().await, AccelState::Testing);
    tokio::task::yield_now().await;

    let monitor_cdn = Arc::clone(&cdn);
    let monitor_eb = Arc::clone(&event_bus);
    let monitor_handle = tokio::spawn(async move { monitor_cdn.monitor_test(monitor_eb).await });

    let deadline = tokio::time::sleep(Duration::from_secs(5));
    tokio::pin!(deadline);

    let mut got_complete = false;

    loop {
        tokio::select! {
            result = rx.recv() => {
                match result? {
                    DownloadEvent::CdnProgress { .. } => {
                        // Progress events are optional in this scenario
                    }
                    DownloadEvent::CdnComplete { state, .. } => {
                        got_complete = true;
                        assert!(
                            state.starts_with("Error:"),
                            "CdnComplete state must be 'Error: ...', got: {state}"
                        );
                        break;
                    }
                    _ => {}
                }
            }
            _ = &mut deadline => {
                break;
            }
        }
    }

    assert!(
        got_complete,
        "monitor_test must emit a CdnComplete event even on error"
    );

    let _outcome = monitor_handle.await?;
    Ok(())
}

// ---------------------------------------------------------------------------
// Hermetic end-to-end tests using injectable CdnProvider + CdnSpeedTestRunner
// ---------------------------------------------------------------------------

struct StaticTestProvider {
    cidrs: &'static [&'static str],
}

#[async_trait::async_trait]
impl CdnProvider for StaticTestProvider {
    fn kind(&self) -> CdnProviderKind {
        CdnProviderKind::Custom
    }

    fn name(&self) -> &str {
        "StaticTest"
    }

    fn default_test_url(&self) -> &str {
        "https://speed.example.test/payload"
    }

    fn fallback_ipv4_cidrs(&self) -> &'static [&'static str] {
        self.cidrs
    }

    fn fallback_ipv6_cidrs(&self) -> &'static [&'static str] {
        &[]
    }

    async fn fetch_ip_ranges(&self, _cancel: CancellationToken) -> CdnIpCache {
        self.fallback_cache()
    }
}

struct StubSpeedTestRunner {
    candidates: Vec<SpeedTestResult>,
    default_node: DefaultNodeResult,
    emit_phases: bool,
}

#[async_trait::async_trait]
impl CdnSpeedTestRunner for StubSpeedTestRunner {
    async fn run_speed_test(
        &self,
        _ips: &[IpAddr],
        _config: &SpeedTestConfig,
        _settings: &AppSettings,
        progress: Option<ProgressFn>,
    ) -> Vec<SpeedTestResult> {
        if self.emit_phases
            && let Some(cb) = progress
        {
            cb(CdnTestPhase::Screening, 1, 2);
            tokio::time::sleep(Duration::from_millis(600)).await;
            cb(CdnTestPhase::MeasuringThroughput, 1, 1);
            tokio::time::sleep(Duration::from_millis(600)).await;
        }
        self.candidates.clone()
    }

    async fn measure_default_node(&self, _settings: &AppSettings) -> DefaultNodeResult {
        self.default_node.clone()
    }
}

#[tokio::test]
async fn hermetic_full_speed_test_pipeline_reaches_ready_with_phases() -> TestResult {
    let event_bus = Arc::new(EventBus::new(1024));
    let mut rx = event_bus.subscribe();

    let best_ip = IpAddr::V4(Ipv4Addr::new(198, 51, 100, 10));
    let provider = Arc::new(StaticTestProvider {
        cidrs: &["198.51.100.0/24"],
    });
    let runner = Arc::new(StubSpeedTestRunner {
        candidates: vec![SpeedTestResult {
            ip: best_ip,
            tcp_latency_ms: 12.5,
            throughput_mbps: Some(85.0),
            error: None,
        }],
        default_node: DefaultNodeResult {
            ip: Some("203.0.113.5".to_string()),
            tcp_latency_ms: 40.0,
            throughput_mbps: Some(25.0),
            error: None,
        },
        emit_phases: true,
    });

    let cdn = Arc::new(CdnService::from_accelerator(Arc::new(
        CdnAccelerator::with_provider_and_runner(provider, runner),
    )));

    cdn.start_test(AppSettings::default()).await?;
    let outcome = cdn.monitor_test(Arc::clone(&event_bus)).await;

    assert_eq!(outcome.state, AccelState::Ready);
    assert_eq!(outcome.active_ip, Some(best_ip));
    assert_eq!(outcome.active_speed_mbps, Some(85.0));

    let mut phases = Vec::new();
    let mut completed = None;
    while let Ok(ev) = rx.try_recv() {
        match ev {
            DownloadEvent::CdnProgress { phase, .. } => phases.push(phase),
            DownloadEvent::CdnComplete {
                state,
                active_ip,
                active_speed_mbps,
            } => completed = Some((state, active_ip, active_speed_mbps)),
            _ => {}
        }
    }

    assert!(
        phases.contains(&"screening".to_string())
            || phases.contains(&"measuringThroughput".to_string()),
        "expected speed test progress phases, got {phases:?}"
    );
    assert_eq!(
        completed,
        Some(("Ready".to_string(), Some(best_ip.to_string()), Some(85.0)))
    );
    Ok(())
}

#[tokio::test]
async fn hermetic_fallback_error_when_default_node_is_faster() -> TestResult {
    let event_bus = Arc::new(EventBus::new(1024));
    let provider = Arc::new(StaticTestProvider {
        cidrs: &["198.51.100.0/24"],
    });
    let runner = Arc::new(StubSpeedTestRunner {
        candidates: vec![SpeedTestResult {
            ip: IpAddr::V4(Ipv4Addr::new(198, 51, 100, 20)),
            tcp_latency_ms: 20.0,
            throughput_mbps: Some(10.0),
            error: None,
        }],
        default_node: DefaultNodeResult {
            ip: Some("203.0.113.5".to_string()),
            tcp_latency_ms: 15.0,
            throughput_mbps: Some(50.0),
            error: None,
        },
        emit_phases: false,
    });

    let cdn = Arc::new(CdnService::from_accelerator(Arc::new(
        CdnAccelerator::with_provider_and_runner(provider, runner),
    )));
    cdn.start_test(AppSettings::default()).await?;
    let outcome = cdn.monitor_test(event_bus).await;

    match outcome.state {
        AccelState::Error(msg) => {
            assert!(
                msg.contains("not faster than default node"),
                "unexpected fallback error: {msg}"
            );
        }
        other => panic!("expected Error fallback state, got {other:?}"),
    }
    assert!(outcome.active_ip.is_none());
    Ok(())
}

#[tokio::test]
async fn hermetic_private_ip_default_node_aborts_for_tun_proxy() -> TestResult {
    let event_bus = Arc::new(EventBus::new(1024));
    let provider = Arc::new(StaticTestProvider {
        cidrs: &["198.51.100.0/24"],
    });
    let runner = Arc::new(StubSpeedTestRunner {
        candidates: vec![SpeedTestResult {
            ip: IpAddr::V4(Ipv4Addr::new(198, 51, 100, 30)),
            tcp_latency_ms: 10.0,
            throughput_mbps: Some(100.0),
            error: None,
        }],
        default_node: DefaultNodeResult {
            ip: Some("10.0.0.1".to_string()),
            tcp_latency_ms: 1.0,
            throughput_mbps: Some(1.0),
            error: None,
        },
        emit_phases: false,
    });

    let cdn = Arc::new(CdnService::from_accelerator(Arc::new(
        CdnAccelerator::with_provider_and_runner(provider, runner),
    )));
    cdn.start_test(AppSettings::default()).await?;
    let outcome = cdn.monitor_test(event_bus).await;

    match outcome.state {
        AccelState::Error(msg) => {
            assert!(
                msg.contains("private IP"),
                "expected private IP TUN proxy warning, got: {msg}"
            );
        }
        other => panic!("expected Error state for private IP, got {other:?}"),
    }
    Ok(())
}

#[tokio::test]
async fn monitor_test_wakes_immediately_on_cancel_without_poll_delay() -> TestResult {
    let event_bus = Arc::new(EventBus::new(64));
    let cdn = Arc::new(CdnService::from_accelerator(Arc::new(
        CdnAccelerator::with_provider(Arc::new(PendingTestProvider)),
    )));

    cdn.start_test(AppSettings::default()).await?;
    let monitor_cdn = Arc::clone(&cdn);
    let monitor_handle = tokio::spawn(async move { monitor_cdn.monitor_test(event_bus).await });

    tokio::time::sleep(Duration::from_millis(20)).await;
    cdn.cancel_test();

    let outcome = tokio::time::timeout(Duration::from_millis(200), monitor_handle)
        .await
        .expect("event-driven monitor must exit before 500ms")?;
    assert_eq!(outcome.state, AccelState::Idle);
    Ok(())
}
