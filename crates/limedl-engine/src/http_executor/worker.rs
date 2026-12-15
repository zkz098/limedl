//! Chunk claim/steal bookkeeping and the per-chunk worker task.

use super::chunk_steal_sync::claim_or_steal_chunk_with_min_size;
#[cfg(test)]
pub(super) use super::chunk_steal_sync::{claim_next_chunk, claim_or_steal_chunk, steal_chunk};
use super::{BatchLimiter, ProgressThrottle, RequestBudget};
use crate::buffer_pool::DownloadBuffer;
use crate::database::Database;
use crate::download::{ChunkWorkerOutcome, ManagedDownload};
use crate::error::{DownloadError, Result};
use crate::http::{validate_segment_response, validate_segment_total};
use crate::manager::DownloadManager;
use crate::manifest::ChunkManifest;
use crate::metalink::{MirrorLease, MirrorPool};
use crate::now_ms;
use crate::rate_limiter::RateLimiter;
use crate::retry::{jittered_backoff_delay, register_retry_penalty};
use crate::types::{DiskType, DownloadState};
use reqwest::{Client, StatusCode};
use std::sync::{Arc, atomic::Ordering};
use tokio::task::JoinSet;
use tokio::time::sleep;
use tokio_util::sync::CancellationToken;

// ── Free helper functions ─────────────────────────────────────────────────────

pub(super) fn current_allocation(managed: &Arc<ManagedDownload>) -> usize {
    managed
        .lock_core()
        .manifest
        .allocated_thread_count
        .unwrap_or(0)
}

pub(super) fn all_chunks_completed(managed: &Arc<ManagedDownload>) -> bool {
    managed
        .lock_core()
        .manifest
        .chunks
        .iter()
        .all(|chunk| chunk.completed)
}

pub fn mark_chunk_released(managed: &Arc<ManagedDownload>, chunk_index: usize, worker_id: usize) {
    let mut core = managed.lock_core();
    if let Some(chunk) = core.manifest.chunks.get_mut(chunk_index) {
        // Only clear the claim if it still belongs to this worker.
        // If tail sprint released it and a new worker claimed it,
        // we must not clear the new worker's claim.
        if chunk.claimed_by == Some(worker_id) {
            chunk.claimed_by = None;
            chunk.dirty = true;
        }
    }
}

pub(super) async fn shutdown_chunk_workers(
    managed: &Arc<ManagedDownload>,
    workers: &mut JoinSet<(usize, Result<ChunkWorkerOutcome>)>,
    active_worker_ids: &mut std::collections::HashSet<usize>,
) {
    workers.abort_all();
    while workers.join_next().await.is_some() {}
    active_worker_ids.clear();
    release_all_chunk_claims(managed);
}

pub(super) fn release_all_chunk_claims(managed: &Arc<ManagedDownload>) {
    let mut core = managed.lock_core();
    for chunk in &mut core.manifest.chunks {
        chunk.claimed_by = None;
        chunk.dirty = true;
    }
    core.manifest.connection_count = 0;
    core.manifest.updated_at_ms = now_ms();
}

pub(super) fn finalize_was_canceled(
    managed: &Arc<ManagedDownload>,
    token: &CancellationToken,
) -> bool {
    if token.is_cancelled() {
        return true;
    }
    let core = managed.lock_core();
    core.manifest.state == DownloadState::Canceled
}

pub(super) struct ChunkWorkerCtx {
    pub(super) managed: Arc<ManagedDownload>,
    pub(super) client: Client,
    pub(super) token: CancellationToken,
    pub(super) file: Arc<std::fs::File>,
    pub(super) max_retries: u32,
    pub(super) db: Arc<Database>,
    pub(super) rate_limiter: Arc<RateLimiter>,
    pub(super) manager: Arc<DownloadManager>,
    pub(super) write_buffer: Option<Arc<DownloadBuffer>>,
    pub(super) disk_type: DiskType,
    pub(super) worker_id: usize,
    pub(super) work_steal_min_split: u64,
    pub(super) mirror_pool: Option<Arc<MirrorPool>>,
    pub(super) claim_times:
        Arc<parking_lot::Mutex<std::collections::HashMap<usize, std::time::Instant>>>,
}

/// Report a failed segment to the mirror it was leased from, if any. The lease
/// already carries its pool, so there is no second `Option` to check.
fn note_mirror_failure(lease: Option<&MirrorLease>) {
    if let Some(lease) = lease {
        lease.report_failure();
    }
}

/// Report how many bytes a mirror delivered.
fn note_mirror_success(lease: Option<&MirrorLease>, bytes: u64) {
    if let Some(lease) = lease {
        lease.report_success(bytes);
    }
}

/// Why a segment fetch did not produce a usable response.
pub(super) enum FetchSegmentError {
    /// 429 while multiple threads are allocated — the supervisor downgrades.
    DowngradeSingleThread,
    /// Transport/other error to propagate.
    Fatal(DownloadError),
}

/// How draining one segment body ended.
pub(super) enum SegmentBody {
    /// The server closed the body (or the dynamic end was reached).
    Exhausted,
    /// The worker must stop with this outcome.
    Stop(ChunkWorkerOutcome),
    /// The body stream was interrupted before reaching the requested end.
    StreamInterrupted(reqwest::Error),
}

/// How one pass of the chunk loop ended.
enum SegmentStep {
    /// Loop again.
    Continue,
    /// Leave `process_chunk` with this outcome.
    Done(ChunkWorkerOutcome),
}

/// Stream-level retry bookkeeping for one chunk's attempt loop.
struct StreamRetry {
    consecutive_errors: u32,
    last_progress: u64,
}

impl StreamRetry {
    fn new(last_progress: u64) -> Self {
        Self {
            consecutive_errors: 0,
            last_progress,
        }
    }

    /// A fully drained segment resets the streak when it made forward progress.
    fn note_drained(&mut self, current: u64) {
        if current > self.last_progress {
            self.last_progress = current;
            self.consecutive_errors = 0;
        }
    }

    /// An interrupted segment restarts the streak at 1 after progress, and
    /// otherwise grows it.
    fn note_interrupted(&mut self, current: u64) {
        if current > self.last_progress {
            self.last_progress = current;
            self.consecutive_errors = 1;
        } else {
            self.consecutive_errors = self.consecutive_errors.saturating_add(1);
        }
    }
}

/// The mutable state one chunk's attempt loop threads through every segment.
struct ChunkAttempt<'a> {
    current: u64,
    original_end: u64,
    budget: RequestBudget,
    retry: StreamRetry,
    last_mirror_url: Option<String>,
    batch: &'a mut BatchLimiter,
    throttle: &'a mut ProgressThrottle,
}

/// Upper bound on the number of separate segment requests one chunk may issue.
const MAX_SEGMENT_FETCHES_PER_CHUNK: u32 = 24;

/// RAII guard tracking live chunk worker tasks on [`ManagedDownload::active_workers`].
struct ActiveWorkerGuard {
    managed: Arc<ManagedDownload>,
}

impl ActiveWorkerGuard {
    fn enter(managed: Arc<ManagedDownload>) -> Self {
        managed.active_workers.fetch_add(1, Ordering::AcqRel);
        Self { managed }
    }
}

impl Drop for ActiveWorkerGuard {
    fn drop(&mut self) {
        self.managed.active_workers.fetch_sub(1, Ordering::AcqRel);
    }
}

impl ChunkWorkerCtx {
    /// Long-lived worker loop: repeatedly claims or steals chunks until
    /// no chunks remain, worker is demoted, or cancellation occurs.
    async fn run(self) -> Result<ChunkWorkerOutcome> {
        let _active_guard = ActiveWorkerGuard::enter(self.managed.clone());
        let mut throttle = ProgressThrottle::new();
        let mut batch = BatchLimiter::new();

        loop {
            if self.token.is_cancelled() {
                return Ok(self.pause_or_cancel(None));
            }

            // Honor demotion or reduction in target worker count
            let allocation = current_allocation(&self.managed);
            if allocation == 0 || self.worker_id >= allocation {
                break;
            }

            let chunk = {
                let mut core = self.managed.lock_core();
                claim_or_steal_chunk_with_min_size(
                    &mut core.manifest,
                    self.worker_id,
                    allocation,
                    self.work_steal_min_split,
                )
            };

            let Some(chunk) = chunk else {
                break;
            };

            self.claim_times
                .lock()
                .insert(chunk.index, std::time::Instant::now());

            let outcome = self
                .process_chunk(&chunk, &mut batch, &mut throttle)
                .await?;

            self.claim_times.lock().remove(&chunk.index);

            match outcome {
                ChunkWorkerOutcome::Finished => {
                    continue;
                }
                other => return Ok(other),
            }
        }

        batch.flush(&self.rate_limiter).await;
        Ok(ChunkWorkerOutcome::Finished)
    }

    /// Process a single chunk to completion, dynamic truncation, or error.
    async fn process_chunk(
        &self,
        chunk: &ChunkManifest,
        batch: &mut BatchLimiter,
        throttle: &mut ProgressThrottle,
    ) -> Result<ChunkWorkerOutcome> {
        let mut piece_retries = 0u32;
        loop {
            let start = {
                let core = self.managed.lock_core();
                core.manifest
                    .chunks
                    .get(chunk.index)
                    .map(|c| c.start + c.downloaded)
                    .unwrap_or(chunk.start + chunk.downloaded)
            };
            let mut state = ChunkAttempt {
                current: start,
                original_end: chunk.end,
                budget: RequestBudget::new(MAX_SEGMENT_FETCHES_PER_CHUNK),
                retry: StreamRetry::new(start),
                last_mirror_url: None,
                batch,
                throttle,
            };

            if state.current > self.dynamic_end(chunk.index, state.original_end) {
                self.release(chunk.index);
                return Ok(ChunkWorkerOutcome::Finished);
            }

            while state.current <= self.dynamic_end(chunk.index, state.original_end) {
                if let SegmentStep::Done(outcome) =
                    self.fetch_segment_once(chunk, &mut state).await?
                {
                    return Ok(outcome);
                }
            }

            match self
                .verify_piece_and_mark_complete(
                    chunk,
                    state.last_mirror_url.as_deref(),
                    &mut piece_retries,
                )
                .await?
            {
                Some(outcome) => return Ok(outcome),
                None => continue,
            }
        }
    }

    /// One pass of the chunk loop: fetch a segment, drain it, and fold the result
    /// into the attempt state. `SegmentStep::Done` means the caller must return
    /// that outcome now; `Err` aborts the chunk.
    async fn fetch_segment_once(
        &self,
        chunk: &ChunkManifest,
        state: &mut ChunkAttempt<'_>,
    ) -> Result<SegmentStep> {
        let dynamic_end = self.dynamic_end(chunk.index, state.original_end);

        if self.token.is_cancelled() {
            return Ok(SegmentStep::Done(self.pause_or_cancel(Some(chunk.index))));
        }

        // Check if tail sprint released our chunk claim
        if self.claim_released(chunk.index) {
            return Ok(SegmentStep::Done(ChunkWorkerOutcome::Finished));
        }

        if let Err(error) = state.budget.charge(format_args!("chunk {}", chunk.index)) {
            self.release(chunk.index);
            return Err(error);
        }

        let mirror_lease = self
            .mirror_pool
            .as_ref()
            .and_then(|p| p.lease_best_mirror());
        let target_url = mirror_lease.as_ref().map(|l| l.url.clone());
        if let Some(ref url) = target_url {
            state.last_mirror_url = Some(url.clone());
        }

        let response = match self
            .fetch_segment(state.current, dynamic_end, target_url.as_deref())
            .await
        {
            Ok(response) => response,
            Err(FetchSegmentError::DowngradeSingleThread) => {
                note_mirror_failure(mirror_lease.as_ref());
                self.release(chunk.index);
                return Ok(SegmentStep::Done(ChunkWorkerOutcome::DowngradeSingleThread));
            }
            Err(FetchSegmentError::Fatal(error)) => {
                note_mirror_failure(mirror_lease.as_ref());
                self.release(chunk.index);
                return Err(error);
            }
        };

        if !self.owns_claim(chunk.index) {
            return Ok(SegmentStep::Done(ChunkWorkerOutcome::Finished));
        }

        if response.status() == StatusCode::OK {
            self.release(chunk.index);
            return Ok(SegmentStep::Done(ChunkWorkerOutcome::RestartSingle));
        }

        let expected_total = self.managed.lock_core().manifest.total_bytes;
        if let Err(error) = validate_segment_response(&response, state.current, dynamic_end)
            .and_then(|()| validate_segment_total(&response, expected_total))
        {
            note_mirror_failure(mirror_lease.as_ref());
            self.release(chunk.index);
            return Err(error);
        }

        self.mark_retrying_as_downloading();

        let seg_start = state.current;
        match self
            .consume_segment(
                response,
                &mut state.current,
                chunk.index,
                state.original_end,
                state.batch,
                state.throttle,
            )
            .await?
        {
            SegmentBody::Exhausted => {
                note_mirror_success(
                    mirror_lease.as_ref(),
                    state.current.saturating_sub(seg_start),
                );
                state.retry.note_drained(state.current);
            }
            SegmentBody::Stop(outcome) => return Ok(SegmentStep::Done(outcome)),
            SegmentBody::StreamInterrupted(err) => {
                tracing::warn!(
                    "Worker {} chunk {} stream interrupted at offset {}/{dynamic_end}: {err}",
                    self.worker_id,
                    chunk.index,
                    state.current
                );
                register_retry_penalty(&self.managed, err.to_string());
                note_mirror_failure(mirror_lease.as_ref());
                state.retry.note_interrupted(state.current);
                if state.retry.consecutive_errors > self.max_retries {
                    self.release(chunk.index);
                    return Err(DownloadError::from(err));
                }
                if let Some(outcome) = self
                    .backoff_or_cancel(chunk.index, state.retry.consecutive_errors)
                    .await
                {
                    return Ok(SegmentStep::Done(outcome));
                }
            }
        }
        Ok(SegmentStep::Continue)
    }

    /// Wait out the retry backoff unless the download is cancelled first.
    async fn backoff_or_cancel(
        &self,
        chunk_idx: usize,
        attempt: u32,
    ) -> Option<ChunkWorkerOutcome> {
        tokio::select! {
            _ = self.token.cancelled() => Some(self.pause_or_cancel(Some(chunk_idx))),
            _ = sleep(jittered_backoff_delay(attempt)) => None,
        }
    }

    /// Clear the "Retrying" marker a previous failure left on the task.
    fn mark_retrying_as_downloading(&self) {
        let mut core = self.managed.lock_core();
        if core.manifest.state == DownloadState::Retrying {
            core.manifest.state = DownloadState::Downloading;
            core.manifest.updated_at_ms = now_ms();
        }
    }

    /// Verify the chunk's piece hash when metalink pieces are configured, then
    /// mark it complete. A mismatch isolates the mirror that served the corrupt
    /// piece, resets the chunk, and retries (when mirrors remain) or fails.
    async fn verify_piece_and_mark_complete(
        &self,
        chunk: &ChunkManifest,
        last_mirror_url: Option<&str>,
        piece_retries: &mut u32,
    ) -> Result<Option<ChunkWorkerOutcome>> {
        if !self.verify_chunk_piece(chunk).await? {
            tracing::warn!(
                "Worker {} chunk {} failed piece checksum verification",
                self.worker_id,
                chunk.index
            );
            if let (Some(pool), Some(url)) = (&self.mirror_pool, last_mirror_url) {
                pool.report_corrupted_piece(url);
            }
            self.reset_chunk_for_retry(chunk.index);
            if self.mirror_pool.is_some() && *piece_retries < self.max_retries {
                *piece_retries += 1;
                return Ok(None);
            }
            self.release(chunk.index);
            return Err(DownloadError::InvalidResponse(format!(
                "piece checksum mismatch for chunk {}",
                chunk.index
            )));
        }

        self.mark_complete(chunk.index);
        Ok(Some(ChunkWorkerOutcome::Finished))
    }

    /// Zero a chunk's progress so the next attempt re-downloads it.
    fn reset_chunk_for_retry(&self, chunk_idx: usize) {
        let mut core = self.managed.lock_core();
        if let Some(c) = core.manifest.chunks.get_mut(chunk_idx) {
            let prev_received = c.downloaded;
            let prev_durable = c.durable_downloaded;
            c.downloaded = 0;
            c.durable_downloaded = 0;
            c.completed = false;
            c.dirty = true;
            core.manifest.downloaded_bytes =
                core.manifest.downloaded_bytes.saturating_sub(prev_received);
            core.durable_bytes = core.durable_bytes.saturating_sub(prev_durable);
        }
    }

    /// Current end for chunk (dynamically updated if work was stolen).
    pub(super) fn dynamic_end(&self, chunk_idx: usize, fallback: u64) -> u64 {
        let core = self.managed.lock_core();
        core.manifest
            .chunks
            .get(chunk_idx)
            .map(|c| c.end)
            .unwrap_or(fallback)
    }

    /// `true` when tail sprint released our claim while the entry still exists.
    fn claim_released(&self, chunk_idx: usize) -> bool {
        let core = self.managed.lock_core();
        core.manifest
            .chunks
            .get(chunk_idx)
            .is_some_and(|chunk| chunk.claimed_by != Some(self.worker_id))
    }

    /// `true` when we still own the claim (a missing entry counts as lost).
    pub(super) fn owns_claim(&self, chunk_idx: usize) -> bool {
        let core = self.managed.lock_core();
        core.manifest
            .chunks
            .get(chunk_idx)
            .and_then(|c| c.claimed_by)
            == Some(self.worker_id)
    }

    /// Mark the claim released (no-op when we already lost it).
    pub(super) fn release(&self, chunk_idx: usize) {
        mark_chunk_released(&self.managed, chunk_idx, self.worker_id);
    }

    /// Release the claim and map the current state to pause/cancel.
    fn pause_or_cancel(&self, chunk_idx: Option<usize>) -> ChunkWorkerOutcome {
        if let Some(idx) = chunk_idx {
            self.release(idx);
        }
        if self.managed.lock_core().manifest.state == DownloadState::Canceled {
            ChunkWorkerOutcome::Canceled
        } else {
            ChunkWorkerOutcome::Paused
        }
    }

    /// Mark the chunk completed if we still own the claim.
    fn mark_complete(&self, chunk_idx: usize) {
        let mut core = self.managed.lock_core();
        if let Some(target) = core.manifest.chunks.get_mut(chunk_idx)
            && target.claimed_by == Some(self.worker_id)
        {
            target.completed = true;
            target.downloaded = target.end.saturating_sub(target.start) + 1;
            target.claimed_by = None;
            target.dirty = true;
        }
        core.manifest.updated_at_ms = now_ms();
    }
}

pub(super) async fn download_chunk(ctx: ChunkWorkerCtx) -> Result<ChunkWorkerOutcome> {
    ctx.run().await
}
