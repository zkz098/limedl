//! Query, resume, URI/mirror management, runtime mode toggles, and the
//! [`DownloadBackend`] trait implementation for [`DownloadManager`].

use std::{path::Path, sync::Arc};

use async_trait::async_trait;

use super::DownloadManager;
use crate::{
    bbr_pcc::BbrPccState,
    download::DEFAULT_RETRIES,
    error::{DownloadError, Result},
    now_ms,
    protocol::DownloadBackend,
    slot_guard::DownloadSlotGuard,
    types::{
        AppSettings, DiskType, DownloadSnapshot, DownloadState, DownloadSummary, Priority,
        StartDownloadRequest, TaskId, ThreadMode,
    },
    url_rewrite::rewrite_url,
};

impl DownloadManager {
    pub async fn resume(&self, download_id: &str) -> Result<DownloadSnapshot> {
        let managed = self.get_managed(download_id).await?;
        // Phase 1: check state (read-only, drop lock before fallible ops)
        {
            let core = managed.lock_core();
            if matches!(
                core.manifest.state,
                DownloadState::Downloading
                    | DownloadState::Retrying
                    | DownloadState::Queued
                    | DownloadState::Verifying
            ) {
                return Err(DownloadError::AlreadyRunning);
            }
            if matches!(core.manifest.state, DownloadState::Canceled) {
                return Err(DownloadError::Canceled);
            }
            if matches!(core.manifest.state, DownloadState::Completed) {
                return Err(DownloadError::NotResumable);
            }
        }

        // Phase 2: refresh mirror URL list from current settings and
        // set Queued state on manifest.
        // NOTE: extract the original URL first, then drop the lock before
        // calling mirror_urls_for() — MutexGuard is not Send and cannot be
        // held across an await point.
        let original_url = {
            let core = managed.lock_core();
            core.manifest.url.clone()
        };
        let new_mirror_urls = self.mirror_urls_for(&original_url).await;
        {
            let mut core = managed.lock_core();
            if new_mirror_urls.len() > 1 {
                // Try to preserve current mirror position across settings changes
                let current_url = core.manifest.mirror_url.as_deref();
                let new_idx = current_url
                    .and_then(|cur| new_mirror_urls.iter().position(|u| u == cur))
                    .unwrap_or(0);
                core.manifest.mirror_urls = new_mirror_urls;
                core.manifest.current_mirror_index = new_idx;
                if let Some(url) = core.manifest.mirror_urls.get(new_idx).cloned() {
                    core.manifest.mirror_url = Some(url.clone());
                    core.manifest.final_url = url;
                }
            }
            core.manifest.state = DownloadState::Queued;
            core.manifest.error = None;
            core.manifest.updated_at_ms = now_ms();
        }
        // Phase 3: reset BBR + PCC controller if adaptive (reads manifest + controller)
        {
            let manifest = managed.lock_core().manifest.clone();
            if manifest.thread_mode == ThreadMode::Adaptive {
                let mut ctrl = managed.lock_controller();
                *ctrl = BbrPccState::initial(
                    manifest.adaptive_profile_snapshot,
                    manifest.desired_thread_count,
                );
            }
        }

        let dm = Arc::new(self.clone());
        self.task_lifecycle
            .spawn_download(dm, managed.clone(), DEFAULT_RETRIES)
            .await?;
        self.scheduler.rebalance_allocations(self).await?;
        self.controls.rebalance_notify.notify_waiters();
        Ok(self.task_lifecycle.build_snapshot(managed))
    }

    pub async fn status(&self, download_id: &str) -> Result<DownloadSnapshot> {
        let managed = self.get_managed(download_id).await?;
        Ok(self.task_lifecycle.build_snapshot(managed))
    }

    pub async fn list(&self) -> Result<Vec<DownloadSummary>> {
        let managed_list: Vec<_> = self.downloads.read().await.values().cloned().collect();
        let mut items: Vec<_> = managed_list
            .into_iter()
            .map(|m| DownloadSummary::from(&self.task_lifecycle.build_snapshot(m)))
            .collect();
        items.sort_by_key(|right| std::cmp::Reverse(right.created_at_ms));
        Ok(items)
    }

    /// Get a single download summary by internal ID.
    pub async fn get_summary(&self, download_id: &str) -> Option<DownloadSummary> {
        let managed = self.downloads.read().await.get(download_id).cloned();
        managed.map(|m| DownloadSummary::from(&self.task_lifecycle.build_snapshot(m)))
    }

    /// Find a non-terminal download by URL. Returns the internal download ID if found.
    pub async fn find_active_by_url(&self, url: &str) -> Option<String> {
        let entries: Vec<_> = self
            .downloads
            .read()
            .await
            .iter()
            .map(|(id, m)| (id.clone(), m.clone()))
            .collect();
        entries.into_iter().find_map(|(id, managed)| {
            let core = managed.lock_core();
            let active = !matches!(
                core.manifest.state,
                DownloadState::Completed | DownloadState::Failed | DownloadState::Canceled
            );
            (core.manifest.url == url && active).then_some(id)
        })
    }

    /// Check whether the given URL matches rewrite rules,
    /// and if so return the list of candidate URLs (in priority order with the original URL
    /// appended as the final fallback). Returns a single-element list (the original URL)
    /// if rewriting is disabled or no rule matches.
    pub async fn mirror_urls_for(&self, url: &str) -> Vec<String> {
        let settings = self.settings_service.get().await;
        if settings.url_rewrite.enabled {
            let rewritten = rewrite_url(url, &settings.url_rewrite);
            if rewritten.len() > 1 || (rewritten.len() == 1 && rewritten[0] != url) {
                return rewritten;
            }
        }
        vec![url.to_string()]
    }

    /// Rewrite a download's HTTP URI candidate list (aria2.changeUri).
    ///
    /// `del_uris` removes one occurrence per entry (aria2's semantics: removing
    /// three copies of the same URI needs three entries); `add_uris` is then
    /// inserted at `position`, or appended when `position` is `None`. At least
    /// one URI must remain. The primary URL, the mirror list, the current
    /// mirror index and the snapshot are kept consistent and persisted.
    ///
    /// Returns `(deleted, added)`.
    pub async fn change_task_uris(
        &self,
        download_id: &str,
        del_uris: &[String],
        add_uris: &[String],
        position: Option<usize>,
    ) -> Result<(usize, usize)> {
        let managed = self
            .downloads
            .read()
            .await
            .get(download_id)
            .cloned()
            .ok_or(DownloadError::NotFound)?;

        let mut deleted = 0usize;
        {
            let mut core = managed.lock_core();
            // Candidate list = primary + mirrors, de-duplicated (mirrors may
            // already contain the primary, as `addUri` stores the whole list).
            let mut candidates: Vec<String> = Vec::new();
            for candidate in
                std::iter::once(core.manifest.url.clone()).chain(core.manifest.mirror_urls.clone())
            {
                if !candidates.contains(&candidate) {
                    candidates.push(candidate);
                }
            }

            for uri in del_uris {
                if let Some(index) = candidates.iter().position(|candidate| candidate == uri) {
                    candidates.remove(index);
                    deleted += 1;
                }
            }
            if candidates.is_empty() {
                return Err(DownloadError::InvalidRequest(
                    "refusing to remove every URI".to_string(),
                ));
            }

            let insert_at = position.unwrap_or(candidates.len()).min(candidates.len());
            for (offset, uri) in add_uris.iter().enumerate() {
                candidates.insert(insert_at + offset, uri.clone());
            }

            let current = core
                .manifest
                .mirror_url
                .clone()
                .filter(|url| candidates.contains(url))
                .unwrap_or_else(|| candidates[0].clone());
            let index = candidates
                .iter()
                .position(|candidate| candidate == &current)
                .unwrap_or(0);
            let now = now_ms();
            core.manifest.url = candidates[0].clone();
            core.manifest.mirror_urls = candidates;
            core.manifest.current_mirror_index = index;
            core.manifest.mirror_url = Some(current.clone());
            core.manifest.final_url = current;
            core.manifest.updated_at_ms = now;
        }

        self.persist(managed).await?;
        Ok((deleted, add_uris.len()))
    }

    pub fn game_mode(&self) -> bool {
        self.disk_io.game_mode()
    }

    pub fn set_game_mode(&self, enabled: bool) {
        self.disk_io.set_game_mode(enabled);
    }

    pub fn set_overclock_mode(&self, enabled: bool) {
        self.concurrency.set_overclock_mode(enabled);
    }

    pub fn overclock_mode(&self) -> bool {
        self.concurrency.overclock_mode()
    }

    /// Resolve the disk type for a given directory path.
    pub async fn resolve_disk_type(&self, dir: &Path) -> DiskType {
        self.disk_io.resolve_disk_type(dir).await
    }

    // ── Concurrent download throttle ────────────────────────────

    /// Try to acquire an HTTP download slot.
    /// Returns `Ok(DownloadSlotGuard)` if under limit, `Err` if at capacity.
    pub fn try_acquire_http(&self) -> std::result::Result<DownloadSlotGuard, DownloadError> {
        self.concurrency.try_acquire_http()
    }

    /// Try to acquire a BT download slot.
    /// Returns `Ok(DownloadSlotGuard)` if under limit, `Err` if at capacity.
    pub fn try_acquire_bt(&self) -> std::result::Result<DownloadSlotGuard, DownloadError> {
        self.concurrency.try_acquire_bt()
    }
}

// ---------------------------------------------------------------------------
//  DownloadBackend implementation for DownloadManager (HTTP backend)
//  Adapts between typed TaskId and internal Uuid-based download IDs.
// ---------------------------------------------------------------------------

#[async_trait]
impl DownloadBackend for DownloadManager {
    async fn start(&self, request: StartDownloadRequest) -> Result<TaskId> {
        let uuid = DownloadManager::start(self, request).await?;
        Ok(TaskId::Http(uuid))
    }

    async fn pause(&self, task_id: &TaskId) -> Result<DownloadSnapshot> {
        let Some(uuid) = task_id.as_http() else {
            return Err(DownloadError::NotFound);
        };
        DownloadManager::pause(self, &uuid.to_string()).await
    }

    async fn resume(&self, task_id: &TaskId) -> Result<DownloadSnapshot> {
        let Some(uuid) = task_id.as_http() else {
            return Err(DownloadError::NotFound);
        };
        DownloadManager::resume(self, &uuid.to_string()).await
    }

    async fn cancel(&self, task_id: &TaskId) -> Result<DownloadSnapshot> {
        let Some(uuid) = task_id.as_http() else {
            return Err(DownloadError::NotFound);
        };
        DownloadManager::cancel(self, &uuid.to_string()).await
    }

    async fn remove(&self, task_id: &TaskId) -> Result<DownloadSnapshot> {
        let Some(uuid) = task_id.as_http() else {
            return Err(DownloadError::NotFound);
        };
        DownloadManager::remove(self, &uuid.to_string()).await
    }

    async fn purge(&self, task_id: &TaskId) -> Result<DownloadSnapshot> {
        let Some(uuid) = task_id.as_http() else {
            return Err(DownloadError::NotFound);
        };
        DownloadManager::purge(self, &uuid.to_string()).await
    }

    async fn task_location(&self, task_id: &TaskId) -> Result<crate::protocol::TaskLocation> {
        let Some(uuid) = task_id.as_http() else {
            return Err(DownloadError::NotFound);
        };
        DownloadManager::task_location(self, &uuid.to_string()).await
    }

    async fn status(&self, task_id: &TaskId) -> Result<DownloadSnapshot> {
        let Some(uuid) = task_id.as_http() else {
            return Err(DownloadError::NotFound);
        };
        DownloadManager::status(self, &uuid.to_string()).await
    }

    async fn list(&self) -> Result<Vec<DownloadSummary>> {
        DownloadManager::list(self).await
    }

    async fn update_settings(&self, settings: &AppSettings) -> Result<()> {
        self.apply_settings(settings.clone()).await?;
        Ok(())
    }

    async fn set_priority(&self, task_id: &TaskId, priority: Priority) -> Result<()> {
        let Some(uuid) = task_id.as_http() else {
            return Err(DownloadError::NotFound);
        };
        let download_id = uuid.to_string();
        let managed = self.get_managed(&download_id).await?;
        {
            let mut core = managed.lock_core();
            core.manifest.priority = priority;
        }
        // Persist to DB
        self.db
            .set_priority_async(download_id, priority as u8)
            .await?;
        Ok(())
    }

    async fn shutdown(&self) {
        tracing::info!("Shutting down download manager...");
        self.task_lifecycle
            .shutdown_with(&self.controls.shutdown_token, self.downloads.as_ref())
            .await;
        // Wait for buffer pool to drain (max 15 seconds to allow large buffers to flush)
        let start = std::time::Instant::now();
        while self.buffer_pool.active_slots() > 0
            && start.elapsed() < std::time::Duration::from_secs(15)
        {
            tokio::time::sleep(std::time::Duration::from_millis(100)).await;
        }
        let remaining = self.buffer_pool.active_slots();
        if remaining > 0 {
            tracing::warn!(
                "Buffer pool drain timed out after 15s, {remaining} slots still active; data may be lost"
            );
        } else {
            tracing::info!("Buffer pool drained successfully");
        }

        // ── WAL checkpoint: truncate WAL file on clean shutdown ──────
        if let Err(e) = self.db.shutdown_async().await {
            tracing::warn!("Failed to checkpoint database WAL on shutdown: {:#}", e);
        }

        // Clear the session dirty marker only after buffers and DB WAL are flushed.
        let marker = self.dirs.state_dir.join("session.dirty");
        if let Err(e) = std::fs::remove_file(&marker)
            && e.kind() != std::io::ErrorKind::NotFound
        {
            tracing::warn!(
                marker = %marker.display(),
                "Failed to remove session dirty marker on clean shutdown: {e}"
            );
        }
    }
}
