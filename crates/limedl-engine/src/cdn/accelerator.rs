use std::net::IpAddr;
use std::sync::Arc;

#[cfg(limedl_loom)]
use loom::sync::{Mutex as PhaseMutex, MutexGuard as PhaseMutexGuard};
#[cfg(not(limedl_loom))]
use parking_lot::{Mutex as PhaseMutex, MutexGuard as PhaseMutexGuard};
use tokio::sync::RwLock;
use tokio_util::sync::CancellationToken;

use crate::cdn::ip_ranges::CdnIpCache;
use crate::cdn::provider::{CdnProvider, CloudflareProvider};
use crate::cdn::resolver::{build_accelerated_client, is_private_ip};
use crate::cdn::speed_test::{
    CdnSpeedTestRunner, CdnTestPhase, DefaultNodeResult, DefaultSpeedTestRunner, SpeedTestConfig,
    SpeedTestResult,
};
use crate::types::AppSettings;

/// Lifecycle state of the CDN accelerator.
#[derive(Debug, Clone, PartialEq)]
pub enum AccelState {
    /// No active test, no accelerated client.
    Idle,
    /// Speed test is in progress (background task running).
    Testing,
    /// Test completed successfully — an accelerated client is available.
    Ready,
    /// Test failed with the given error message.
    Error(String),
}

/// Consistent snapshot of the active CDN test phase and its `(current, total)` counts.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
struct PhaseSnapshot {
    phase: Option<CdnTestPhase>,
    current: u64,
    total: u64,
}

/// Synchronizes phase transitions and progress counts under a short-lived sync mutex
/// so readers never observe a phase from one stage paired with counts from another.
#[derive(Debug, Default)]
struct PhaseTracker {
    inner: PhaseMutex<PhaseSnapshot>,
}

impl PhaseTracker {
    fn new() -> Self {
        Self {
            inner: PhaseMutex::new(PhaseSnapshot::default()),
        }
    }

    #[cfg(not(limedl_loom))]
    fn lock_inner(&self) -> PhaseMutexGuard<'_, PhaseSnapshot> {
        self.inner.lock()
    }

    #[cfg(limedl_loom)]
    fn lock_inner(&self) -> PhaseMutexGuard<'_, PhaseSnapshot> {
        self.inner.lock().expect("phase tracker mutex poisoned")
    }

    fn set(&self, phase: CdnTestPhase, current: u64, total: u64) {
        *self.lock_inner() = PhaseSnapshot {
            phase: Some(phase),
            current,
            total,
        };
    }

    fn clear(&self) {
        *self.lock_inner() = PhaseSnapshot::default();
    }

    fn snapshot(&self) -> (Option<CdnTestPhase>, u64, u64) {
        let guard = self.lock_inner();
        (guard.phase, guard.current, guard.total)
    }
}

/// State machine that manages the CDN acceleration lifecycle.
///
/// Callers wrap this in an `Arc<CdnAccelerator>` and pass it to methods that
/// spawn background tasks.
pub struct CdnAccelerator {
    state: RwLock<AccelState>,
    active_ip: RwLock<Option<IpAddr>>,
    active_speed_mbps: RwLock<Option<f64>>,
    cancel_token: RwLock<Option<CancellationToken>>,
    accelerated_client: RwLock<Option<reqwest::Client>>,
    /// Synchronized `(phase, current, total)` written from sync progress callbacks
    /// and sampled atomically via `phase_snapshot()`.
    phase: PhaseTracker,
    all_candidates: RwLock<Vec<SpeedTestResult>>,
    default_node: RwLock<Option<DefaultNodeResult>>,
    /// Shared IP range cache — populated by `start_test()` and available
    /// for `is_cloudflare_domain()` from `resolve_client()`.
    ip_cache: RwLock<Option<CdnIpCache>>,
    /// Active CDN Provider (defaults to Cloudflare).
    provider: RwLock<Arc<dyn CdnProvider>>,
    /// Injectable speed-test strategy (defaults to live network probing).
    speed_test_runner: Arc<dyn CdnSpeedTestRunner>,
    /// Broadcasts revision increments whenever `state` or `phase` changes so
    /// [`crate::cdn::service::CdnService::monitor_test`] wakes without polling.
    change_tx: tokio::sync::watch::Sender<u64>,
    /// Whether the provider was explicitly injected via [`Self::with_provider`]
    /// and should not be overwritten from `AppSettings` during `start_test`.
    custom_provider: bool,
}

impl Default for CdnAccelerator {
    fn default() -> Self {
        Self::new()
    }
}

impl CdnAccelerator {
    /// Create a new accelerator in [`AccelState::Idle`].
    pub fn new() -> Self {
        let mut this = Self::with_provider(Arc::new(CloudflareProvider));
        this.custom_provider = false;
        this
    }

    /// Create a new accelerator with a specific [`CdnProvider`].
    pub fn with_provider(provider: Arc<dyn CdnProvider>) -> Self {
        Self::with_provider_and_runner(provider, Arc::new(DefaultSpeedTestRunner))
    }

    /// Create a new accelerator with explicit [`CdnProvider`] and [`CdnSpeedTestRunner`] strategies.
    pub fn with_provider_and_runner(
        provider: Arc<dyn CdnProvider>,
        speed_test_runner: Arc<dyn CdnSpeedTestRunner>,
    ) -> Self {
        let (change_tx, _) = tokio::sync::watch::channel(0u64);
        Self {
            state: RwLock::new(AccelState::Idle),
            active_ip: RwLock::new(None),
            active_speed_mbps: RwLock::new(None),
            cancel_token: RwLock::new(None),
            accelerated_client: RwLock::new(None),
            phase: PhaseTracker::new(),
            all_candidates: RwLock::new(Vec::new()),
            default_node: RwLock::new(None),
            ip_cache: RwLock::new(None),
            provider: RwLock::new(provider),
            speed_test_runner,
            change_tx,
            custom_provider: true,
        }
    }

    fn notify_change(&self) {
        self.change_tx.send_modify(|v| *v = v.wrapping_add(1));
    }

    fn set_phase(&self, phase: CdnTestPhase, current: u64, total: u64) {
        self.phase.set(phase, current, total);
        self.notify_change();
    }

    fn clear_phase(&self) {
        self.phase.clear();
        self.notify_change();
    }

    /// Subscribe to state/phase revision ticks emitted on every status or progress change.
    pub fn subscribe_changes(&self) -> tokio::sync::watch::Receiver<u64> {
        self.change_tx.subscribe()
    }

    /// Return the active CDN provider.
    pub async fn provider(&self) -> Arc<dyn CdnProvider> {
        self.provider.read().await.clone()
    }

    /// Set a new CDN provider.
    pub async fn set_provider(&self, provider: Arc<dyn CdnProvider>) {
        let mut p = self.provider.write().await;
        *p = provider;
    }

    /// Kick off a CDN speed test in a background task.
    ///
    /// The method returns immediately after setting the state to
    /// [`AccelState::Testing`] and spawning the work.  If a test is already
    /// running the call is a no-op.
    ///
    /// When the background test finishes, the best candidate IP is applied via
    /// [`apply_ip`](Self::apply_ip) and the state moves to
    /// [`AccelState::Ready`].  On error the state moves to
    /// [`AccelState::Error`].
    pub async fn start_test(self: &Arc<Self>, settings: AppSettings) -> anyhow::Result<()> {
        {
            let mut state = self.state.write().await;
            if *state == AccelState::Testing {
                return Ok(()); // already running — idempotent
            }
            *state = AccelState::Testing;
        }
        self.notify_change();

        if !self.custom_provider {
            // Set provider from settings.
            let provider = create_provider_from_settings(&settings);
            self.set_provider(provider).await;
        }

        // Reset stored results from any previous run.
        *self.active_ip.write().await = None;
        *self.active_speed_mbps.write().await = None;

        let token = CancellationToken::new();
        *self.cancel_token.write().await = Some(token.clone());

        let this = Arc::clone(self);

        tokio::spawn(async move {
            // ── Phase: FetchingRanges ────────────────────────────
            tracing::info!("cdn test: phase=FetchingRanges");
            this.set_phase(CdnTestPhase::FetchingRanges, 0, 0);

            let provider = this.provider.read().await.clone();
            let range_data = provider.fetch_ip_ranges(token.child_token()).await;

            // Check cancellation before starting the heavy work.
            if token.is_cancelled() {
                tracing::info!("cdn test: cancelled during FetchingRanges");
                *this.state.write().await = AccelState::Idle;
                this.clear_phase();
                return;
            }

            // Store the fetched cache for use by is_cloudflare_domain().
            *this.ip_cache.write().await = Some(range_data.clone());

            let ips = range_data.all_addrs();
            tracing::info!(
                provider = provider.name(),
                "cdn test: got {} IPs (v4={} v6={} fallback={})",
                ips.len(),
                range_data.ipv4_addrs.len(),
                range_data.ipv6_addrs.len(),
                range_data.from_fallback,
            );

            if ips.is_empty() {
                let err_msg = format!("no {} IPs available", provider.name());
                tracing::error!("cdn test: {err_msg}");
                *this.state.write().await = AccelState::Error(err_msg);
                this.clear_phase();
                return;
            }

            // ── Phase: Screening → MeasuringThroughput ──────────
            tracing::info!(
                provider = provider.name(),
                "cdn test: phase=Screening → MeasuringThroughput, {} IPs",
                ips.len()
            );
            let config = SpeedTestConfig {
                test_url: provider.default_test_url().to_string(),
                ..Default::default()
            };
            let acc_ref = Arc::clone(&this);
            let progress_cb: crate::cdn::speed_test::ProgressFn =
                Box::new(move |phase, current, total| {
                    // Direct sync update + watch wake — no tokio::spawn needed.
                    acc_ref.set_phase(phase, current, total);
                });

            let (results, default_node) = tokio::select! {
                _ = token.cancelled() => {
                    tracing::info!("cdn test: cancelled during speed test");
                    *this.state.write().await = AccelState::Idle;
                    this.clear_phase();
                    return;
                }
                r = async {
                    tokio::join!(
                        this.speed_test_runner.run_speed_test(
                            &ips,
                            &config,
                            &settings,
                            Some(progress_cb),
                        ),
                        this.speed_test_runner.measure_default_node(&settings),
                    )
                } => r,
            };

            if token.is_cancelled() {
                tracing::info!("cdn test: cancelled after speed test completed");
                *this.state.write().await = AccelState::Idle;
                this.clear_phase();
                return;
            }

            *this.all_candidates.write().await = results.clone();
            *this.default_node.write().await = Some(default_node.clone());

            // Check if default node DNS resolved to a private IP — indicates
            // TUN proxy / VPN intercepting DNS. Abort the test with a clear warning.
            if let Some(ref dn_ip_str) = default_node.ip
                && let Ok(dn_ip) = dn_ip_str.parse::<std::net::IpAddr>()
                && is_private_ip(&dn_ip)
            {
                let msg = format!(
                    "DNS resolved to private IP {dn_ip}. CDN acceleration may be interfered with by a TUN proxy or similar tool."
                );
                tracing::warn!("cdn test: {msg}");
                *this.state.write().await = AccelState::Error(msg);
                this.clear_phase();
                return;
            }

            let best = results.into_iter().next();

            match best {
                Some(result) => {
                    let speed = result.throughput_mbps.unwrap_or(0.0);

                    let should_fallback = if let Some(dn_speed) = default_node.throughput_mbps {
                        let best_worse = result.throughput_mbps.is_none_or(|s| s < dn_speed);
                        if best_worse {
                            tracing::info!(
                                "cdn test: fallback — best candidate {speed:.2} MB/s < default {dn_speed:.2} MB/s, keeping default routing",
                            );
                        }
                        best_worse
                    } else {
                        false
                    };

                    if should_fallback {
                        let dn_speed = default_node.throughput_mbps.unwrap_or(0.0);
                        *this.state.write().await = AccelState::Error(format!(
                            "best candidate {speed:.2} MB/s is not faster than default node {dn_speed:.2} MB/s — keeping default routing"
                        ));
                    } else {
                        if result.throughput_mbps.is_some() {
                            tracing::info!(
                                "cdn test: best candidate ip={} speed={speed:.2} MB/s latency={:.1}ms (selected by throughput)",
                                result.ip,
                                result.tcp_latency_ms,
                            );
                        } else {
                            tracing::info!(
                                "cdn test: best candidate ip={} latency={:.1}ms (throughput test failed for all, selected by latency fallback)",
                                result.ip,
                                result.tcp_latency_ms,
                            );
                        }
                        match this.apply_ip(result.ip, speed, &settings).await {
                            Ok(()) => {
                                tracing::info!("cdn test: state=Ready, accelerated client built");
                            }
                            Err(e) => {
                                tracing::error!(
                                    "cdn test: failed to build accelerated client: {e}"
                                );
                                *this.state.write().await = AccelState::Error(format!(
                                    "failed to build accelerated client: {e}"
                                ));
                            }
                        }
                    }
                }
                None => {
                    tracing::error!(
                        "cdn test: no candidates at all — screening produced zero reachable IPs"
                    );
                    *this.state.write().await =
                        AccelState::Error("no reachable CDN IPs — all candidates failed".into());
                }
            }

            this.clear_phase();
        });

        Ok(())
    }

    /// Cancel any running speed test and set state back to [`AccelState::Idle`].
    ///
    /// If no test is active this is a no-op.  Uses [`RwLock::try_write`] so it
    /// is safe to call from within an async runtime (e.g. a `#[tokio::test]` or
    /// a UI bridge command).  If the lock cannot be acquired immediately the
    /// background task will still observe the cancellation and clean up.
    pub fn cancel_test(&self) {
        if let Ok(mut guard) = self.cancel_token.try_write()
            && let Some(token) = guard.take()
        {
            token.cancel();
        }
        if let Ok(mut guard) = self.state.try_write() {
            *guard = AccelState::Idle;
        }
        self.notify_change();
    }

    /// Return a clone of the current accelerator state.
    pub async fn status(&self) -> AccelState {
        self.state.read().await.clone()
    }

    /// Build an accelerated `reqwest::Client` for the given IP, store it, and
    /// move the state to [`AccelState::Ready`].
    pub async fn apply_ip(
        &self,
        ip: IpAddr,
        speed_mbps: f64,
        settings: &AppSettings,
    ) -> anyhow::Result<()> {
        let provider = self.provider.read().await.clone();
        let test_url = provider.default_test_url();
        let hostname = reqwest::Url::parse(test_url)
            .ok()
            .and_then(|u| u.host_str().map(|h| h.to_string()))
            .unwrap_or_else(|| "speed.cloudflare.com".to_string());

        let client = build_accelerated_client(&hostname, ip, settings)
            .map_err(|e| anyhow::anyhow!("{e}"))?;

        *self.accelerated_client.write().await = Some(client);
        *self.active_ip.write().await = Some(ip);
        *self.active_speed_mbps.write().await = Some(speed_mbps);
        *self.state.write().await = AccelState::Ready;
        self.notify_change();

        Ok(())
    }

    /// Restore the accelerator state from persisted settings.
    ///
    /// Called at startup to re-apply the previously selected CDN IP so that
    /// downloads can use acceleration immediately without re-running the speed test.
    pub async fn init_from_settings(self: &Arc<Self>, settings: &AppSettings) {
        let cdn = &settings.cdn_acceleration;
        let provider = create_provider_from_settings(settings);
        self.set_provider(provider).await;

        if !cdn.enabled {
            return;
        }
        let Some(ip_str) = cdn.active_ip.as_deref() else {
            return;
        };
        let Ok(ip) = ip_str.parse::<IpAddr>() else {
            tracing::warn!("cdn init: invalid persisted IP '{ip_str}', clearing");
            return;
        };
        let speed = cdn.active_speed_mbps.unwrap_or(0.0);
        match self.apply_ip(ip, speed, settings).await {
            Ok(()) => {
                tracing::info!(
                    "cdn init: restored active IP {ip} at {speed:.2} MB/s from settings"
                );
            }
            Err(e) => {
                tracing::warn!("cdn init: failed to restore active IP {ip}: {e}");
            }
        }
    }

    /// Reset the accelerator to [`AccelState::Idle`], dropping all stored data
    /// including the accelerated client.
    pub async fn clear(&self) {
        *self.state.write().await = AccelState::Idle;
        *self.active_ip.write().await = None;
        *self.active_speed_mbps.write().await = None;
        *self.cancel_token.write().await = None;
        *self.accelerated_client.write().await = None;
        self.clear_phase();
        *self.all_candidates.write().await = Vec::new();
        *self.default_node.write().await = None;
    }

    /// Return a clone of the accelerated client if the state is
    /// [`AccelState::Ready`], otherwise `None`.
    pub async fn get_client(&self) -> Option<reqwest::Client> {
        self.accelerated_client.read().await.clone()
    }

    /// Return the active accelerated IP, or None if not set.
    pub async fn active_ip(&self) -> Option<IpAddr> {
        *self.active_ip.read().await
    }

    /// Return the measured throughput in MB/s, or None if not set.
    pub async fn active_speed_mbps(&self) -> Option<f64> {
        *self.active_speed_mbps.read().await
    }

    /// Return an atomic snapshot of `(phase, current, total)` so callers never
    /// observe a phase paired with progress counts from a different stage.
    pub async fn phase_snapshot(&self) -> (Option<CdnTestPhase>, u64, u64) {
        self.phase.snapshot()
    }

    /// Return the current test phase, or None if no test is active.
    pub async fn phase(&self) -> Option<CdnTestPhase> {
        self.phase.snapshot().0
    }

    /// Return the current phase progress as (current, total).
    pub async fn phase_progress(&self) -> (u64, u64) {
        let (_, current, total) = self.phase.snapshot();
        (current, total)
    }

    /// Return all candidates from the most recent speed test.
    pub async fn candidates(&self) -> Vec<SpeedTestResult> {
        self.all_candidates.read().await.clone()
    }

    pub async fn default_node(&self) -> Option<DefaultNodeResult> {
        self.default_node.read().await.clone()
    }

    /// Return a clone of the IP range cache, or None if no test has run yet.
    ///
    /// Used by [`crate::cdn::resolver::is_cloudflare_domain`] to check
    /// Cloudflare CIDR membership with live (rather than static) data.
    pub async fn ip_cache(&self) -> Option<CdnIpCache> {
        self.ip_cache.read().await.clone()
    }
}

/// Construct a [`CdnProvider`] based on [`AppSettings`].
pub fn create_provider_from_settings(settings: &AppSettings) -> Arc<dyn CdnProvider> {
    let cdn = &settings.cdn_acceleration;
    match cdn.provider.as_str() {
        "fastly" => Arc::new(crate::cdn::provider::FastlyProvider),
        "custom" => {
            let test_url = cdn
                .custom_test_url
                .as_deref()
                .filter(|s| !s.trim().is_empty())
                .unwrap_or("https://speed.cloudflare.com/__down?bytes=25000000");
            let cidrs_str = cdn.custom_cidrs.as_deref().unwrap_or("");
            let mut v4 = Vec::new();
            let mut v6 = Vec::new();
            for part in cidrs_str
                .split(&[',', '\n', ';', ' '][..])
                .map(|s| s.trim())
                .filter(|s| !s.is_empty())
            {
                if part.contains(':') {
                    v6.push(part.to_string());
                } else {
                    v4.push(part.to_string());
                }
            }
            Arc::new(crate::cdn::provider::CustomCdnProvider::new(
                "Custom", test_url, v4, v6,
            ))
        }
        _ => Arc::new(crate::cdn::provider::CloudflareProvider),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::Ipv4Addr;

    /// Smoke: verify initial state and basic lifecycle via `apply_ip` / `clear`.
    #[tokio::test]
    async fn test_lifecycle() {
        let acc = Arc::new(CdnAccelerator::new());

        // ── Idle ─────────────────────────────────────────────────
        assert_eq!(acc.status().await, AccelState::Idle);
        assert!(acc.get_client().await.is_none());
        assert!(acc.phase().await.is_none());
        assert_eq!(acc.phase_progress().await, (0, 0));
        assert!(acc.candidates().await.is_empty());
        assert!(acc.ip_cache().await.is_none());

        // ── Apply IP → Ready ─────────────────────────────────────
        let ip = IpAddr::V4(Ipv4Addr::new(127, 0, 0, 1));
        let settings = AppSettings::default();
        acc.apply_ip(ip, 100.0, &settings).await.unwrap();

        assert_eq!(acc.status().await, AccelState::Ready);
        assert_eq!(*acc.active_ip.read().await, Some(ip));
        assert_eq!(*acc.active_speed_mbps.read().await, Some(100.0));
        assert!(acc.get_client().await.is_some());

        // ── Clear → Idle ─────────────────────────────────────────
        acc.clear().await;
        assert_eq!(acc.status().await, AccelState::Idle);
        assert!(acc.get_client().await.is_none());
        assert!(acc.active_ip.read().await.is_none());
        assert!(acc.phase().await.is_none());
        assert_eq!(acc.phase_progress().await, (0, 0));
        assert!(acc.candidates().await.is_empty());
    }

    /// Verify that `cancel_test` moves the state to Idle and the background
    /// task respects the cancellation token.
    #[tokio::test]
    async fn test_cancel() {
        let acc = Arc::new(CdnAccelerator::new());
        let settings = AppSettings::default();

        acc.start_test(settings).await.unwrap();
        assert_eq!(acc.status().await, AccelState::Testing);

        acc.cancel_test();
        assert_eq!(acc.status().await, AccelState::Idle);

        // Double-cancel is safe.
        acc.cancel_test();
        assert_eq!(acc.status().await, AccelState::Idle);
    }

    /// After `clear()` the accelerated client must be dropped (clone returns
    /// `None`).
    #[tokio::test]
    async fn test_clear_drops_client() {
        let acc = Arc::new(CdnAccelerator::new());
        let ip = IpAddr::V4(Ipv4Addr::new(127, 0, 0, 1));
        let settings = AppSettings::default();

        acc.apply_ip(ip, 50.0, &settings).await.unwrap();
        let client = acc.get_client().await;
        assert!(client.is_some(), "client must exist after apply_ip");

        acc.clear().await;

        assert_eq!(acc.status().await, AccelState::Idle);
        assert!(
            acc.get_client().await.is_none(),
            "client must be None after clear"
        );
        assert!(acc.active_ip.read().await.is_none());
        assert!(acc.active_speed_mbps.read().await.is_none());
        assert!(acc.phase().await.is_none());
        assert_eq!(acc.phase_progress().await, (0, 0));
        assert!(acc.candidates().await.is_empty());
    }

    /// `candidates()` returns empty vec initially and after clear.
    #[tokio::test]
    async fn test_candidates_storage() {
        let acc = Arc::new(CdnAccelerator::new());

        // Initially empty.
        assert!(acc.candidates().await.is_empty());

        // Simulate storing a result by writing directly.
        let result = SpeedTestResult {
            ip: IpAddr::V4(Ipv4Addr::new(1, 2, 3, 4)),
            tcp_latency_ms: 5.0,
            throughput_mbps: Some(100.0),
            error: None,
        };
        *acc.all_candidates.write().await = vec![result.clone()];

        let stored = acc.candidates().await;
        assert_eq!(stored.len(), 1);
        assert_eq!(stored[0].ip, IpAddr::V4(Ipv4Addr::new(1, 2, 3, 4)));
        assert_eq!(stored[0].tcp_latency_ms, 5.0);
        assert_eq!(stored[0].throughput_mbps, Some(100.0));

        // Clear resets candidates.
        acc.clear().await;
        assert!(acc.candidates().await.is_empty());
    }

    #[tokio::test]
    async fn test_provider_switching_and_fastly() {
        use crate::cdn::provider::{CdnProviderKind, CustomCdnProvider, FastlyProvider};

        let acc = Arc::new(CdnAccelerator::new());
        assert_eq!(acc.provider().await.kind(), CdnProviderKind::Cloudflare);

        let fastly = Arc::new(FastlyProvider);
        acc.set_provider(fastly).await;
        assert_eq!(acc.provider().await.kind(), CdnProviderKind::Fastly);
        assert_eq!(acc.provider().await.name(), "Fastly");

        let custom = Arc::new(CustomCdnProvider::new(
            "MyCustomCDN",
            "https://example.com/test",
            vec!["1.2.3.0/24".to_string()],
            vec![],
        ));
        let custom_acc = CdnAccelerator::with_provider(custom);
        assert_eq!(custom_acc.provider().await.kind(), CdnProviderKind::Custom);
        assert_eq!(
            custom_acc.provider().await.default_test_url(),
            "https://example.com/test"
        );
    }
}

#[cfg(all(test, limedl_loom))]
mod loom_tests {
    use super::*;

    #[test]
    fn phase_snapshot_never_tears_across_transitions() {
        loom::model(|| {
            let tracker = loom::sync::Arc::new(PhaseTracker::new());
            let writer = loom::sync::Arc::clone(&tracker);
            let reader = loom::sync::Arc::clone(&tracker);

            let t_write = loom::thread::spawn(move || {
                writer.set(CdnTestPhase::FetchingRanges, 0, 0);
                writer.set(CdnTestPhase::Screening, 12, 64);
                writer.set(CdnTestPhase::MeasuringThroughput, 3, 5);
                writer.clear();
            });

            let t_read = loom::thread::spawn(move || {
                for _ in 0..2 {
                    let snap = reader.snapshot();
                    match snap {
                        (None, 0, 0)
                        | (Some(CdnTestPhase::FetchingRanges), 0, 0)
                        | (Some(CdnTestPhase::Screening), 12, 64)
                        | (Some(CdnTestPhase::MeasuringThroughput), 3, 5) => {}
                        other => panic!("torn phase snapshot observed: {other:?}"),
                    }
                }
            });

            t_write.join().unwrap();
            t_read.join().unwrap();
        });
    }

    #[test]
    fn phase_clear_never_exposes_stale_counts() {
        loom::model(|| {
            let tracker = loom::sync::Arc::new(PhaseTracker::new());
            tracker.set(CdnTestPhase::Screening, 40, 100);

            let t_clear = {
                let tracker = loom::sync::Arc::clone(&tracker);
                loom::thread::spawn(move || {
                    tracker.clear();
                })
            };
            let t_update = {
                let tracker = loom::sync::Arc::clone(&tracker);
                loom::thread::spawn(move || {
                    tracker.set(CdnTestPhase::MeasuringThroughput, 2, 5);
                })
            };
            let t_read = {
                let tracker = loom::sync::Arc::clone(&tracker);
                loom::thread::spawn(move || {
                    let snap = tracker.snapshot();
                    match snap {
                        (None, 0, 0)
                        | (Some(CdnTestPhase::Screening), 40, 100)
                        | (Some(CdnTestPhase::MeasuringThroughput), 2, 5) => {}
                        other => panic!("torn phase/clear snapshot observed: {other:?}"),
                    }
                })
            };

            t_clear.join().unwrap();
            t_update.join().unwrap();
            t_read.join().unwrap();
        });
    }
}
