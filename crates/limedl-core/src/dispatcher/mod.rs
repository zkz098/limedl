//! Unified dispatch layer for download operations and system services.
//!
//! `Dispatcher` wraps [`BackendRegistry`], [`EventBus`], and shared system services
//! ([`SettingsService`], [`DiskIoService`], [`ConcurrencyManager`], [`CdnService`])
//! to provide a single code path for:
//! - Core download lifecycle operations (start/pause/resume/cancel/remove/purge/status/list)
//! - BT-specific queries (peers, trackers, pieces, files, speed limits)
//! - Settings management (get, save, reset, mirror resolution)
//! - Disk and I/O status (disk detection, game mode, IO baseline)
//! - Overclock mode toggle and query
//! - Multi-protocol aggregation (active download detection across all backends)
//!
//! **Scope of the facade.** Cross-protocol operations (lifecycle, settings,
//! disk/IO, aggregation, the BT queries below) must go through this layer. The
//! aria2 RPC surface is deliberately *not* fully generic — `getOption` reads the
//! HTTP manifest, `tellStatus.files` asks the BT engine — so the aria2 layer
//! (the separate `limedl-rpc` crate, which sits *above* this one) reaches the
//! concrete backends through its own `RpcContext`'s `http()` / `bt()` accessors,
//! which are the only sanctioned downcasts in that crate. Do not add new
//! `get_typed` calls anywhere else.

mod integrity;
mod shell;

pub use integrity::ChecksumTarget;
pub use shell::{OsShellOpener, ShellOpener};

use std::path::Path;
use std::sync::Arc;

use crate::backend_registry::BackendRegistry;
#[cfg(feature = "bt")]
use crate::bt_backend::{LazyBtBackend, info_hash_to_engine};
use crate::cdn::CdnService;
use crate::error::{DownloadError, Result};
use crate::event_bus::{DownloadEvent, EventBus};
use crate::services::{ConcurrencyManager, DiskIoService, IoStatusSnapshot, SettingsService};
use crate::types::{
    AppSettings, DiskType, DownloadSnapshot, DownloadState, DownloadSummary, Priority,
    StartDownloadRequest, TaskId,
};
#[cfg(feature = "bt")]
use crate::types::{
    BtFileStatus, BtPeerInfo, BtPieceInfo, BtRuntimeStatus, BtTrackerInfo, TorrentFileEntry,
};

/// Build the Dispatcher's shared HTTP client (used for tracker-list fetch and
/// checksum probing) so it honors `settings.proxy` and standard timeouts.
pub(crate) fn build_dispatcher_http_client(settings: &AppSettings) -> Result<reqwest::Client> {
    crate::http_client_factory::configure_client_builder(reqwest::Client::builder(), settings)?
        .redirect(reqwest::redirect::Policy::limited(5))
        .timeout(std::time::Duration::from_secs(15))
        .user_agent(concat!("limedl/", env!("CARGO_PKG_VERSION")))
        .build()
        .map_err(|e| DownloadError::Internal(format!("Failed to build HTTP client: {e}")))
}

/// Unified dispatch layer holding references to the backend registry,
/// event bus, and core system services.
#[derive(Clone)]
pub struct Dispatcher {
    registry: Arc<BackendRegistry>,
    event_bus: Arc<EventBus>,
    settings_service: Option<Arc<SettingsService>>,
    disk_io: Option<Arc<DiskIoService>>,
    concurrency: Option<Arc<ConcurrencyManager>>,
    cdn_service: Option<Arc<CdnService>>,
    http_client: Option<Arc<parking_lot::RwLock<reqwest::Client>>>,
    shell_opener: Arc<dyn ShellOpener>,
}

impl Dispatcher {
    /// Construct a basic Dispatcher (for tests or minimal environments).
    pub fn new(registry: Arc<BackendRegistry>, event_bus: Arc<EventBus>) -> Self {
        Self {
            registry,
            event_bus,
            settings_service: None,
            disk_io: None,
            concurrency: None,
            cdn_service: None,
            http_client: None,
            shell_opener: Arc::new(OsShellOpener),
        }
    }

    /// Construct a Dispatcher backed by a real [`SettingsService`] but without the
    /// disk/CDN/concurrency services. Used by the UI test fixture, which needs the
    /// real settings read/write path without a full `bootstrap()`.
    pub fn with_settings_service(
        registry: Arc<BackendRegistry>,
        event_bus: Arc<EventBus>,
        settings_service: Arc<SettingsService>,
    ) -> Self {
        Self {
            registry,
            event_bus,
            settings_service: Some(settings_service),
            disk_io: None,
            concurrency: None,
            cdn_service: None,
            http_client: None,
            shell_opener: Arc::new(OsShellOpener),
        }
    }

    /// Construct a fully equipped Dispatcher with all system services.
    pub fn full(
        registry: Arc<BackendRegistry>,
        event_bus: Arc<EventBus>,
        settings_service: Arc<SettingsService>,
        disk_io: Arc<DiskIoService>,
        concurrency: Arc<ConcurrencyManager>,
        cdn_service: Arc<CdnService>,
        http_client: reqwest::Client,
    ) -> Self {
        Self {
            registry,
            event_bus,
            settings_service: Some(settings_service),
            disk_io: Some(disk_io),
            concurrency: Some(concurrency),
            cdn_service: Some(cdn_service),
            http_client: Some(Arc::new(parking_lot::RwLock::new(http_client))),
            shell_opener: Arc::new(OsShellOpener),
        }
    }

    /// Override the shell-open strategy (used by headless UI tests).
    pub fn with_shell_opener(mut self, shell_opener: Arc<dyn ShellOpener>) -> Self {
        self.shell_opener = shell_opener;
        self
    }

    /// Get a reference to the underlying registry.
    pub fn registry(&self) -> &Arc<BackendRegistry> {
        &self.registry
    }

    /// Get a reference to the event bus.
    pub fn event_bus(&self) -> &Arc<EventBus> {
        &self.event_bus
    }

    /// Get a reference to the settings service if configured.
    pub fn settings_service(&self) -> Option<&Arc<SettingsService>> {
        self.settings_service.as_ref()
    }

    /// Get a reference to the disk I/O service if configured.
    pub fn disk_io_service(&self) -> Option<&Arc<DiskIoService>> {
        self.disk_io.as_ref()
    }

    /// Get a reference to the concurrency manager if configured.
    pub fn concurrency(&self) -> Option<&Arc<ConcurrencyManager>> {
        self.concurrency.as_ref()
    }

    /// Get a reference to the CDN service if configured.
    pub fn cdn_service(&self) -> Option<&Arc<CdnService>> {
        self.cdn_service.as_ref()
    }

    /// Publish a `DownloadEvent::Updated` for the given snapshot.
    pub fn emit_updated(&self, snapshot: &DownloadSnapshot) {
        let summary = DownloadSummary::from(snapshot);
        self.event_bus.publish(DownloadEvent::Updated {
            summary: Box::new(summary),
        });
    }

    // ── Core download lifecycle ──────────────────────────────────────

    /// Start a new download.
    /// Automatically populates mirror URLs from settings if not explicitly provided.
    pub async fn start(&self, mut request: StartDownloadRequest) -> Result<TaskId> {
        if request.mirror_urls.is_none() {
            let mirrors = self.resolve_mirror_urls(&request.url).await;
            if mirrors.len() > 1 {
                request.mirror_urls = Some(mirrors);
            }
        }

        let kind = request
            .classify_kind()
            .map_err(|_| DownloadError::UnsupportedScheme)?;
        let backend = self.registry.by_kind(kind)?;
        let task_id = backend.start(request).await?;

        // Emit initial snapshot for immediate UI synchronization
        if let Ok(snapshot) = backend.status(&task_id).await {
            self.emit_updated(&snapshot);
        }

        Ok(task_id)
    }

    /// Pause a download. Emits `DownloadEvent::Updated` on success.
    pub async fn pause(&self, task_id: &TaskId) -> Result<DownloadSnapshot> {
        let backend = self.registry.dispatch(task_id)?;
        let snapshot = backend.pause(task_id).await?;
        self.emit_updated(&snapshot);
        Ok(snapshot)
    }

    /// Resume a download. Emits `DownloadEvent::Updated` on success.
    pub async fn resume(&self, task_id: &TaskId) -> Result<DownloadSnapshot> {
        let backend = self.registry.dispatch(task_id)?;
        let snapshot = backend.resume(task_id).await?;
        self.emit_updated(&snapshot);
        Ok(snapshot)
    }

    /// Cancel a download. Emits `DownloadEvent::Updated` on success.
    pub async fn cancel(&self, task_id: &TaskId) -> Result<DownloadSnapshot> {
        let backend = self.registry.dispatch(task_id)?;
        let snapshot = backend.cancel(task_id).await?;
        self.emit_updated(&snapshot);
        Ok(snapshot)
    }

    /// Remove a download (keep files). Emits `DownloadEvent::Updated` on success.
    pub async fn remove(&self, task_id: &TaskId) -> Result<DownloadSnapshot> {
        let backend = self.registry.dispatch(task_id)?;
        let snapshot = backend.remove(task_id).await?;
        self.emit_updated(&snapshot);
        Ok(snapshot)
    }

    /// Purge a download (delete files too). Emits `DownloadEvent::Updated` on success.
    pub async fn purge(&self, task_id: &TaskId) -> Result<DownloadSnapshot> {
        let backend = self.registry.dispatch(task_id)?;
        let snapshot = backend.purge(task_id).await?;
        self.emit_updated(&snapshot);
        Ok(snapshot)
    }

    /// Set the priority of a download. Emits `DownloadEvent::Updated` on success.
    pub async fn set_priority(&self, task_id: &TaskId, priority: Priority) -> Result<()> {
        let backend = self.registry.dispatch(task_id)?;
        backend.set_priority(task_id, priority).await?;
        if let Ok(snapshot) = backend.status(task_id).await {
            self.emit_updated(&snapshot);
        }
        Ok(())
    }

    /// Open destination directory / select file in system file explorer.
    pub async fn open_in_explorer(&self, task_id: &TaskId) -> Result<()> {
        let backend = self.registry.dispatch(task_id)?;
        let loc = backend.task_location(task_id).await?;
        self.shell_opener.open_in_explorer(task_id, &loc)
    }

    /// Open the downloaded file with the OS default handler.
    pub async fn open_file(&self, task_id: &TaskId) -> Result<()> {
        let backend = self.registry.dispatch(task_id)?;
        let loc = backend.task_location(task_id).await?;
        self.shell_opener.open_file(task_id, &loc)
    }

    /// Open the task's download directory in the system file manager.
    pub async fn open_dir(&self, task_id: &TaskId) -> Result<()> {
        let backend = self.registry.dispatch(task_id)?;
        let loc = backend.task_location(task_id).await?;
        self.shell_opener.open_dir(task_id, &loc)
    }

    /// Get the current status (read-only, no emit).
    pub async fn status(&self, task_id: &TaskId) -> Result<DownloadSnapshot> {
        let backend = self.registry.dispatch(task_id)?;
        backend.status(task_id).await
    }

    /// List all downloads across all registered backends (polymorphic).
    pub async fn list(&self) -> Result<Vec<DownloadSummary>> {
        Ok(self.registry.list_all().await)
    }

    /// Check if any registered backend currently has active downloads.
    /// Aggregates all protocols (HTTP + BT), eliminating protocol-specific blindness.
    pub async fn has_active_downloads(&self) -> bool {
        let all = self.registry.list_all().await;
        all.iter()
            .any(|s| matches!(s.state, DownloadState::Downloading))
    }

    // ── Settings management ──────────────────────────────────────────

    /// Retrieve current application settings.
    pub async fn get_settings(&self) -> Result<AppSettings> {
        if let Some(s) = &self.settings_service {
            Ok(s.get().await)
        } else {
            Err(DownloadError::Internal(
                "SettingsService not configured".into(),
            ))
        }
    }

    /// Retrieve current application settings in a blocking context.
    pub fn get_settings_blocking(&self) -> Result<AppSettings> {
        if let Some(s) = &self.settings_service {
            Ok(s.get_blocking())
        } else {
            Err(DownloadError::Internal(
                "SettingsService not configured".into(),
            ))
        }
    }

    /// Save new application settings: updates SettingsService (single source of truth),
    /// broadcasts to all backends, and syncs CDN and Concurrency limits.
    pub async fn save_settings(&self, new_settings: &AppSettings) -> Result<AppSettings> {
        let replacement = new_settings.clone();
        self.save_settings_with(move |settings| {
            *settings = replacement.clone();
            Ok(())
        })
        .await
    }

    /// Transactional save: `mutate` edits the *current* settings in place before
    /// they are normalized, persisted and broadcast. Prefer this over
    /// read-clone-mutate-save, which can clobber a concurrent update.
    pub async fn save_settings_with<F>(&self, mutate: F) -> Result<AppSettings>
    where
        F: FnOnce(&mut AppSettings) -> Result<()>,
    {
        let saved = if let Some(s) = &self.settings_service {
            s.update_with(mutate).await?
        } else {
            // Minimal dispatcher (tests): no persistence, apply to a default.
            let mut candidate = AppSettings::default();
            mutate(&mut candidate)?;
            candidate
        };

        // Broadcast settings to all backends
        self.registry.update_all_settings(&saved).await?;

        if let Some(dm) = self.registry.get_typed::<crate::manager::DownloadManager>() {
            crate::logging::apply_logging_settings(&saved.logging, dm.dirs.state_dir()).map_err(
                |error| {
                    DownloadError::InvalidResponse(format!(
                        "failed to apply logging settings: {error}"
                    ))
                },
            )?;
        }

        // Sync CDN acceleration service
        if let Some(cdn) = &self.cdn_service
            && !saved.cdn_acceleration.enabled
        {
            cdn.clear().await;
        }

        // Sync ConcurrencyManager limits (covers both Traditional and Automatic)
        if let Some(concurrency) = &self.concurrency {
            let max_http = match saved.scheduler.mode {
                crate::types::SchedulerMode::Traditional => {
                    saved.scheduler.traditional.max_parallel_tasks
                }
                crate::types::SchedulerMode::Automatic => {
                    saved.scheduler.automatic.max_parallel_threads
                }
            };
            let max_bt = (saved.bt.max_downloads as usize).clamp(1, 1000);
            concurrency.update_limits(max_http, max_bt);
            concurrency.rebalance_notify.notify_waiters();
        }
        // Ensure buffer pool limits & rate limiter are hot-reloaded even if
        // a backend broadcast was skipped (e.g., registry had no Http backend
        // in unit tests). DownloadManager::apply_settings already does this
        // via broadcast, but we keep a direct sync for robustness.
        if let Some(disk) = &self.disk_io {
            disk.buffer_pool().update_limits(
                saved.io_baseline.buffer_limit_mb,
                saved.io_baseline.game_mode_buffer_mb,
                saved.io_baseline.max_parallel_hdd,
                saved.io_baseline.game_mode_max_parallel,
            );
        }

        // Rebuild Dispatcher-owned HTTP client so proxy changes take effect
        // immediately without restarting the process.
        if let Some(client_lock) = &self.http_client {
            match build_dispatcher_http_client(&saved) {
                Ok(new_client) => {
                    *client_lock.write() = new_client;
                }
                Err(err) => {
                    tracing::warn!(
                        "failed to rebuild Dispatcher HTTP client after settings change: {err}"
                    );
                }
            }
        }

        Ok(saved)
    }

    /// Factory reset application settings to defaults and broadcast.
    pub async fn factory_reset(&self) -> Result<AppSettings> {
        let defaults = AppSettings::default();
        self.save_settings(&defaults).await
    }

    /// Returns the default download directory if set.
    pub async fn default_download_dir(&self) -> Option<String> {
        if let Some(s) = &self.settings_service {
            s.default_download_dir().await
        } else {
            None
        }
    }

    /// Resolve candidate mirror URLs based on URL rewrite rules.
    pub async fn resolve_mirror_urls(&self, url: &str) -> Vec<String> {
        if let Some(s) = &self.settings_service {
            let settings = s.get().await;
            if settings.url_rewrite.enabled {
                let rewritten = crate::url_rewrite::rewrite_url(url, &settings.url_rewrite);
                if rewritten.len() > 1 || (rewritten.len() == 1 && rewritten[0] != url) {
                    return rewritten;
                }
            }
        }
        vec![url.to_string()]
    }

    /// Fetch and normalize tracker list from remote URL (capped at 2 MiB).
    pub async fn fetch_tracker_list(&self, url: &str) -> Result<Vec<String>> {
        const MAX_TRACKER_LIST_BYTES: usize = 2 * 1024 * 1024;

        let client = if let Some(c) = &self.http_client {
            c.read().clone()
        } else {
            reqwest::Client::builder()
                .redirect(reqwest::redirect::Policy::limited(5))
                .timeout(std::time::Duration::from_secs(15))
                .build()
                .map_err(|e| DownloadError::Internal(format!("Failed to build HTTP client: {e}")))?
        };

        let mut resp =
            client.get(url).send().await.map_err(|e| {
                DownloadError::Internal(format!("Failed to fetch tracker list: {e}"))
            })?;
        if let Some(len) = resp.content_length()
            && len > MAX_TRACKER_LIST_BYTES as u64
        {
            return Err(DownloadError::Internal(format!(
                "Tracker list response exceeds maximum allowed size ({len} bytes > {MAX_TRACKER_LIST_BYTES} bytes)"
            )));
        }
        let mut raw = Vec::new();
        while let Some(chunk) = resp
            .chunk()
            .await
            .map_err(|e| DownloadError::Internal(format!("Failed to read tracker list: {e}")))?
        {
            if raw.len().saturating_add(chunk.len()) > MAX_TRACKER_LIST_BYTES {
                return Err(DownloadError::Internal(format!(
                    "Tracker list response exceeds maximum allowed size ({MAX_TRACKER_LIST_BYTES} bytes)"
                )));
            }
            raw.extend_from_slice(&chunk);
        }
        let text = String::from_utf8_lossy(&raw);
        let normalized = crate::settings::normalize_tracker_list_lossy(&text);
        Ok(normalized
            .lines()
            .map(|l| l.trim().to_string())
            .filter(|l| !l.is_empty())
            .collect())
    }

    // ── Disk & I/O operations ────────────────────────────────────────

    /// Detect disk type for a single path.
    pub fn detect_disk_type(&self, path: &Path) -> Result<DiskType> {
        if let Some(disk) = &self.disk_io {
            Ok(disk.detect_disk_type(path))
        } else {
            Ok(crate::file_ops::detect_disk_type(path))
        }
    }

    /// Detect disk types for all volumes.
    pub fn detect_all_disk_types(&self) -> std::collections::HashMap<String, DiskType> {
        if let Some(disk) = &self.disk_io {
            disk.detect_all_disk_types()
        } else {
            crate::file_ops::detect_all_disk_types()
        }
    }

    /// Get buffer pool and IO status payload.
    pub fn get_io_status(&self) -> Result<IoStatusSnapshot> {
        if let Some(disk) = &self.disk_io {
            Ok(disk.get_io_status())
        } else {
            Err(DownloadError::Internal(
                "DiskIoService not configured".into(),
            ))
        }
    }

    /// Toggle or set game mode on the buffer pool.
    pub fn toggle_game_mode(&self, enabled: Option<bool>) -> Result<bool> {
        if let Some(disk) = &self.disk_io {
            Ok(disk.toggle_game_mode(enabled))
        } else {
            Err(DownloadError::Internal(
                "DiskIoService not configured".into(),
            ))
        }
    }

    pub fn game_mode(&self) -> bool {
        self.disk_io
            .as_ref()
            .map(|d| d.game_mode())
            .unwrap_or(false)
    }

    // ── Concurrency & Overclock ──────────────────────────────────────

    /// Query overclock mode status.
    pub fn get_overclock_mode(&self) -> bool {
        self.concurrency
            .as_ref()
            .map(|c| c.overclock_mode())
            .unwrap_or(false)
    }

    /// Toggle or set overclock mode.
    pub fn toggle_overclock_mode(&self, enabled: Option<bool>) -> Result<bool> {
        if let Some(c) = &self.concurrency {
            Ok(c.toggle_overclock_mode(enabled))
        } else {
            Err(DownloadError::Internal(
                "ConcurrencyManager not configured".into(),
            ))
        }
    }

    // ── BT-specific operations ───────────────────────────────────────

    #[cfg(feature = "bt")]
    fn bt_backend(&self) -> std::result::Result<&LazyBtBackend, DownloadError> {
        self.registry
            .get_typed::<LazyBtBackend>()
            .ok_or_else(|| DownloadError::Internal("BT backend not registered".into()))
    }

    /// Get BT engine runtime status (DHT, peer counts, etc.).
    #[cfg(feature = "bt")]
    pub fn bt_runtime_status(&self) -> Result<BtRuntimeStatus> {
        Ok(self.bt_backend()?.runtime_status())
    }

    /// Set per-torrent speed limits (download / upload, bytes/sec).
    #[cfg(feature = "bt")]
    pub fn bt_set_speed_limit(
        &self,
        task_id: &TaskId,
        download_limit_bps: Option<u64>,
        upload_limit_bps: Option<u64>,
    ) -> Result<()> {
        let TaskId::Bt(info_hash) = task_id else {
            return Err(DownloadError::InvalidRequest(
                "speed limit only supported for BT tasks".into(),
            ));
        };
        self.bt_backend()?.set_speed_limit(
            info_hash_to_engine(info_hash),
            download_limit_bps,
            upload_limit_bps,
        );
        Ok(())
    }

    /// Preview a torrent file from URL or local path without starting a download.
    #[cfg(feature = "bt")]
    pub async fn bt_preview_torrent(&self, source: &str) -> Result<Vec<TorrentFileEntry>> {
        self.bt_backend()?.preview_torrent(source).await
    }

    #[cfg(feature = "bt")]
    fn bt_task<'a>(
        &'a self,
        task_id: &'a TaskId,
    ) -> Result<(&'a LazyBtBackend, &'a crate::types::InfoHash)> {
        let TaskId::Bt(info_hash) = task_id else {
            return Err(DownloadError::InvalidRequest("Not a BT task".into()));
        };
        Ok((self.bt_backend()?, info_hash))
    }

    /// Get peer info for a BT task.
    #[cfg(feature = "bt")]
    pub fn bt_get_peers(&self, task_id: &TaskId) -> Result<Vec<BtPeerInfo>> {
        let (bt, info_hash) = self.bt_task(task_id)?;
        bt.get_peers(info_hash_to_engine(info_hash))
    }

    /// Get tracker list for a BT task.
    #[cfg(feature = "bt")]
    pub fn bt_get_trackers(&self, task_id: &TaskId) -> Result<Vec<BtTrackerInfo>> {
        let (bt, info_hash) = self.bt_task(task_id)?;
        bt.get_trackers(info_hash_to_engine(info_hash))
    }

    /// Get piece info for a BT task.
    #[cfg(feature = "bt")]
    pub fn bt_get_pieces(&self, task_id: &TaskId) -> Result<Vec<BtPieceInfo>> {
        let (bt, info_hash) = self.bt_task(task_id)?;
        bt.get_pieces(info_hash_to_engine(info_hash))
    }

    /// Get file status for a BT task.
    #[cfg(feature = "bt")]
    pub fn bt_get_files(&self, task_id: &TaskId) -> Result<Vec<BtFileStatus>> {
        let (bt, info_hash) = self.bt_task(task_id)?;
        bt.get_torrent_files(info_hash_to_engine(info_hash))
    }

    /// Update which files are included in a BT download.
    #[cfg(feature = "bt")]
    pub async fn bt_update_files(
        &self,
        task_id: &TaskId,
        included_indices: Vec<usize>,
    ) -> Result<()> {
        let (bt, info_hash) = self.bt_task(task_id)?;
        bt.update_torrent_files(info_hash_to_engine(info_hash), included_indices)
            .await
    }
}
