//! Startup recovery, database persistence, and shared actor/infrastructure
//! accessors for [`DownloadManager`].

use std::{path::Path, sync::Arc};

use anyhow::Context;
use foldhash::HashMap;
use parking_lot::Mutex;
use tokio::sync::RwLock;
use tokio_util::sync::CancellationToken;

use super::{DownloadManager, RuntimeControls};
use crate::{
    alt_svc::AltSvcManager,
    bbr_pcc::BbrPccState,
    buffer_pool::{BufferPool, IoWorker},
    database::Database,
    download::{DEFAULT_RETRIES, DownloadCore, ManagedDownload, WaitState},
    error::Result,
    event_bus::EventBus,
    now_ms,
    rate_limiter::RateLimiter,
    services::{ConcurrencyManager, SettingsService},
    types::DownloadState,
};

impl DownloadManager {
    /// Load all downloads from the persistence store on startup.
    ///
    /// Called from `DownloadManager::new()`. Reconstructs `ManagedDownload`
    /// entries from stored `Manifest` rows.
    pub fn load_downloads_from_db(&self) -> Result<()> {
        let manifests = self
            .db
            .list_download_headers()
            .context("failed to load downloads from database")?;

        for mut manifest in manifests {
            let destination_exists = Path::new(&manifest.destination_path).exists();
            let temp_exists = Path::new(&manifest.temp_path).exists();

            if manifest.state == DownloadState::Verifying && destination_exists && !temp_exists {
                manifest.state = DownloadState::Completed;
                manifest.updated_at_ms = now_ms();
            }

            // Downloads that were actively downloading before crash: keep as Downloading.
            // They will be picked up by the scheduler on the next rebalance cycle.
            // Downloads in other non-terminal states become Paused.
            match manifest.state {
                DownloadState::Downloading => {
                    // Was actively downloading; reset connection state but keep Downloading
                    // so the scheduler will re-allocate threads on next rebalance.
                    manifest.connection_count = 0;
                    manifest.allocated_thread_count = Some(0);
                    manifest.updated_at_ms = now_ms();
                }
                DownloadState::Retrying | DownloadState::Verifying | DownloadState::Queued => {
                    manifest.state = DownloadState::Paused;
                    manifest.connection_count = 0;
                    manifest.allocated_thread_count = Some(0);
                    manifest.updated_at_ms = now_ms();
                }
                _ => {} // Completed, Failed, Canceled, Paused — no change needed
            }

            // Lazy chunk loading: only load chunks for non-terminal downloads.
            // Completed / Failed / Canceled downloads don't need chunks at startup;
            // they'll be loaded on-demand if the user resumes or inspects them.
            let needs_chunks = !matches!(
                manifest.state,
                DownloadState::Completed | DownloadState::Failed | DownloadState::Canceled
            );
            if needs_chunks {
                manifest.chunks = self.db.load_chunks(&manifest.id).unwrap_or_default();
                // A freshly loaded manager owns no chunk workers yet, so every
                // persisted claim belongs to a process that is gone. A stale
                // claim would make `claim_next_chunk` skip the chunk while
                // `chunks` still reports work to do — the resumed run could
                // stall on a range no worker is allowed to take. Only an
                // actual shutdown releases claims before persisting; clearing
                // them here is the crash-recovery equivalent.
                for chunk in &mut manifest.chunks {
                    chunk.claimed_by = None;
                }
            }

            let managed = Arc::new(ManagedDownload {
                core: Mutex::new(DownloadCore::new(manifest.clone())),
                runtime: Mutex::new(None),
                controller: Mutex::new(BbrPccState::initial(
                    manifest.adaptive_profile_snapshot,
                    manifest.desired_thread_count,
                )),
                stop_notify: tokio::sync::Notify::new(),
                allocation_notify: tokio::sync::Notify::new(),
                active_workers: std::sync::atomic::AtomicUsize::new(0),
                pieces: Mutex::new(None),
            });

            tokio::task::block_in_place(|| {
                self.downloads
                    .blocking_write()
                    .insert(manifest.id.clone(), managed);
            });
        }
        Ok(())
    }

    /// Full persistence of a download manifest to the database.
    ///
    /// Called on state transitions (start, pause, resume, etc.) and
    /// when a download finishes or fails.
    pub async fn persist(&self, managed: Arc<ManagedDownload>) -> Result<()> {
        // A full upsert writes the whole task row, so the received counter has to
        // be replaced by the durable one here too. The chunks carry their own
        // durable counter and are substituted inside `chunk_to_params`.
        let manifest = {
            let core = managed.lock_core();
            let mut manifest = core.manifest.clone();
            manifest.downloaded_bytes = core.durable_bytes.min(manifest.downloaded_bytes);
            manifest
        };
        self.db
            .insert_download_async(manifest)
            .await
            .context("failed to persist download to database")?;
        Ok(())
    }

    /// Spawn workers for any downloads recovered in an active state from a
    /// previous crashed session (which have `runtime == None` after `load_downloads_from_db`).
    pub async fn resume_recovered_downloads(&self) {
        self.spawn_orphan_cleanup().await;
        let recovered: Vec<Arc<ManagedDownload>> = {
            let downloads = self.downloads.read().await;
            downloads
                .values()
                .filter(|m| {
                    m.lock_runtime().is_none()
                        && matches!(
                            m.lock_core().manifest.state,
                            DownloadState::Downloading
                                | DownloadState::Retrying
                                | DownloadState::Verifying
                        )
                })
                .cloned()
                .collect()
        };
        if recovered.is_empty() {
            return;
        }
        let dm = Arc::new(self.clone());
        for managed in recovered {
            if let Err(error) = self
                .task_lifecycle
                .spawn_download(dm.clone(), managed, DEFAULT_RETRIES)
                .await
            {
                tracing::warn!("spawn recovered download failed: {error}");
            }
        }
        if let Err(error) = self.scheduler.rebalance_allocations(self).await {
            tracing::warn!("rebalance recovered downloads failed: {error}");
        }
        self.controls.rebalance_notify.notify_waiters();
    }
}

// ── Shared infrastructure & actor delegation accessors ─────────────────────

impl DownloadManager {
    pub fn db(&self) -> &Arc<Database> {
        &self.db
    }

    pub fn event_bus(&self) -> &Arc<EventBus> {
        &self.event_bus
    }

    pub fn rate_limiter(&self) -> &Arc<RateLimiter> {
        &self.rate_limiter
    }

    pub fn buffer_pool(&self) -> &Arc<BufferPool> {
        &self.buffer_pool
    }

    pub fn io_worker(&self) -> &IoWorker {
        &self.io_worker
    }

    pub fn settings_service(&self) -> &Arc<SettingsService> {
        &self.settings_service
    }

    pub fn concurrency(&self) -> &Arc<ConcurrencyManager> {
        &self.concurrency
    }

    pub fn downloads(&self) -> &Arc<RwLock<HashMap<String, Arc<ManagedDownload>>>> {
        &self.downloads
    }

    pub fn controls(&self) -> &RuntimeControls {
        &self.controls
    }

    pub fn alt_svc(&self) -> &Arc<AltSvcManager> {
        &self.http.alt_svc
    }

    pub fn prepare_fresh_temp_file(&self, managed: &Arc<ManagedDownload>) -> Result<()> {
        self.task_lifecycle.prepare_fresh_temp_file(managed)
    }

    pub fn reset_progress(&self, managed: &Arc<ManagedDownload>, force_single_stream: bool) {
        self.task_lifecycle
            .reset_progress(managed, force_single_stream)
    }

    pub fn emit_progress(&self, managed: &Arc<ManagedDownload>) {
        self.task_lifecycle
            .emit_progress_to(self.event_bus(), managed);
    }

    pub fn emit_single_summary(&self, managed: &Arc<ManagedDownload>) {
        self.task_lifecycle
            .emit_single_summary_to(self.event_bus(), managed);
    }

    pub fn cleanup_files(&self, managed: &Arc<ManagedDownload>) -> Result<()> {
        self.task_lifecycle.cleanup_files(managed)
    }

    pub fn record_progress(
        &self,
        managed: &Arc<ManagedDownload>,
        chunk_index: Option<usize>,
        bytes: u64,
    ) {
        self.task_lifecycle
            .record_progress(managed, chunk_index, bytes)
    }

    pub async fn wait_until_active(
        &self,
        managed: &Arc<ManagedDownload>,
        token: &CancellationToken,
    ) -> WaitState {
        self.task_lifecycle
            .wait_until_active_with(&self.controls.rebalance_notify, managed, token)
            .await
    }

    pub async fn evict_completed(&self) -> usize {
        let limit = self.settings_service.get().await.max_in_memory_downloads;
        self.task_lifecycle
            .evict_completed_from_map(limit, self.downloads.as_ref())
            .await
    }

    pub async fn rebalance_allocations(&self) -> Result<()> {
        self.scheduler.rebalance_allocations(self).await
    }
}
