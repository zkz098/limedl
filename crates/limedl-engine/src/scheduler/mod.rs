//! Scheduler and rebalance logic — extracted from manager.rs
//! (Phase 5 of the manager.rs split).
//!
//! Contains the background scheduler loop and adaptive BBR + PCC thread rebalancing.
//!
//! `Scheduler` is an independent actor type. All its methods receive a
//! `&DownloadManager` or `Arc<DownloadManager>` parameter to access shared
//! state.

use std::{
    path::Path,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    time::Duration,
};

use foldhash::HashMap;
use parking_lot::Mutex;
use reqwest::Url;

use crate::{
    download::{DEFAULT_FIXED_THREADS, MAX_TRADITIONAL_THREADS, log_background_error},
    error::Result,
    manager::DownloadManager,
    manifest::Manifest,
    types::{AppSettings, DiskType, DownloadState, SchedulerMode, SpeedLimitSlot, ThreadMode},
};

mod adaptive;
mod rebalance;

use adaptive::*;
use rebalance::*;

const SCHEDULER_TICK: Duration = Duration::from_secs(2);
/// Idle scheduler tick when no downloads are active or queued. Reduces timer wakeups.
const IDLE_SCHEDULER_TICK: Duration = Duration::from_secs(30);

/// Maximum concurrent connections (threads) allowed to a single hostname.
const MAX_CONNECTIONS_PER_HOST: usize = 16;

/// Rebalance passes a task may spend waiting for a slot before automatic mode
/// rotates it in by preempting the lowest-ranked active task.
///
/// At the default 2 s tick this is roughly 30 s; event-driven rebalances can
/// make it sooner.  The bound is what keeps the active set stable: without it
/// the allocator would either starve the tail forever or (as it used to) churn
/// the active set every tick.
const AUTOMATIC_ROTATION_PASSES: u32 = 15;

/// Scheduler state that must survive between rebalance passes.
///
/// Automatic mode used to be stateless and re-derive the active set from the
/// *remaining* bytes of every task.  Because a running task's remaining bytes
/// only ever shrink while a queued task's stay frozen, the ranking fed back on
/// itself and the active set flipped every tick.  The allocator now keys on
/// static task properties and remembers how long each task has waited.
#[derive(Debug, Default)]
struct AutomaticRebalanceState {
    /// Consecutive rebalance passes each eligible task has spent with no
    /// threads.  Drives which task the next rotation promotes.
    waiting_passes: HashMap<String, u32>,
    /// Passes since the last rotation, capped below [`AUTOMATIC_ROTATION_PASSES`]
    /// when there is nothing to rotate (every task fits).
    passes_since_rotation: u32,
}

/// Actor type for scheduler and rebalance logic.
///
/// Methods that need shared state receive `&DownloadManager`; `DownloadManager`
/// holds `Arc<Scheduler>` for delegation.
pub struct Scheduler {
    /// Persisted across passes so allocations stay sticky and starvation is
    /// detectable; see [`AutomaticRebalanceState`].
    automatic: Mutex<AutomaticRebalanceState>,
    /// Track whether active tasks (Downloading, Queued, Retrying) exist so the
    /// scheduler loop can back off to `IDLE_SCHEDULER_TICK` when idle.
    has_active_tasks: AtomicBool,
}

impl Default for Scheduler {
    fn default() -> Self {
        Self::new()
    }
}

impl Scheduler {
    pub fn new() -> Self {
        Self {
            automatic: Mutex::new(AutomaticRebalanceState::default()),
            has_active_tasks: AtomicBool::new(true),
        }
    }

    /// Start the background scheduler loop (750ms tick or rebalance_notify).
    /// Consumes `self: Arc<Self>` to keep the scheduler alive, and
    /// `dm: Arc<DownloadManager>` for the spawned task.
    pub fn start_scheduler_loop(self: Arc<Self>, dm: Arc<DownloadManager>) {
        let rebalance_notify = dm.controls().rebalance_notify.clone();
        let shutdown_token = dm.controls().shutdown_token.clone();
        let settings_service = dm.settings_service().clone();
        let dm_weak = Arc::downgrade(&dm);
        drop(dm);
        tokio::spawn(async move {
            let mut consecutive_rebalance_failures: u32 = 0;
            loop {
                let tick = if self.has_active_tasks.load(Ordering::Acquire) {
                    let s = settings_service.get().await;
                    if s.scheduler.expert_mode {
                        Duration::from_millis(s.scheduler.expert.scheduler_tick_ms)
                    } else {
                        SCHEDULER_TICK
                    }
                } else {
                    IDLE_SCHEDULER_TICK
                };
                tokio::select! {
                    _ = tokio::time::sleep(tick) => {}
                    _ = rebalance_notify.notified() => {}
                    _ = shutdown_token.cancelled() => { tracing::info!("Scheduler loop shutting down"); break; }
                }
                let Some(dm) = dm_weak.upgrade() else {
                    break;
                };
                self.apply_speed_limit_schedule(dm.as_ref()).await;
                if let Err(error) = self.update_adaptive_targets(dm.as_ref()).await {
                    log_background_error("update adaptive targets", &error);
                }
                match self.rebalance_allocations(dm.as_ref()).await {
                    Ok(()) => consecutive_rebalance_failures = 0,
                    Err(error) => {
                        consecutive_rebalance_failures += 1;
                        if consecutive_rebalance_failures >= 3 {
                            tracing::error!(
                                "rebalance_allocations failed {consecutive_rebalance_failures} consecutive times: {error:#}"
                            );
                        } else {
                            log_background_error("rebalance allocations", &error);
                        }
                    }
                }
            }
        });
    }

    /// Update adaptive (BBR + PCC) thread targets for all active downloads.
    ///
    /// Deliberately **not** gated on `settings.proxy.mode`: the tuner used to
    /// bail out whenever a proxy was configured, a leftover from the removed
    /// network-learning feature it was coupled to (it also silently disabled
    /// overclock mode, which lives behind the same guard). Proxied transfers
    /// must adapt like any other transfer.
    ///
    /// Every target change is mirrored into the task snapshot, so the value the
    /// API exposes (the WebUI "target thread count") never lags behind the
    /// manifest.
    pub async fn update_adaptive_targets(&self, dm: &DownloadManager) -> Result<()> {
        let settings = dm.settings_service().get().await;
        if settings.scheduler.mode != SchedulerMode::Automatic {
            return Ok(());
        }

        let adaptive_cap = settings.scheduler.automatic.max_threads_per_task.max(1);
        let min_threads = settings.scheduler.automatic.min_threads_per_task.max(1);
        let active_rate_limit_bps = dm.rate_limiter().current_rate();

        let downloads = dm.downloads().read().await;

        // ── Overclock mode: pin all adaptive tasks at max threads ──────────
        if dm.concurrency().overclock_mode() {
            pin_overclock_targets(downloads.values(), adaptive_cap);
            return Ok(());
        }

        update_all_adaptive(
            downloads.values(),
            &settings,
            active_rate_limit_bps,
            adaptive_cap,
            min_threads,
        );

        Ok(())
    }

    /// Rebalance thread allocations across all active downloads.
    pub async fn rebalance_allocations(&self, dm: &DownloadManager) -> Result<()> {
        let settings = dm.settings_service().get().await;
        let max_parallel_hdd = dm.buffer_pool().effective_max_parallel() as usize;

        // Phase 1: collect all Arc references under the read lock, then drop it
        let (mut entries, all_downloads) = {
            let guard = dm.downloads().read().await;
            let entries: Vec<_> = guard.values().cloned().collect();
            let all_downloads = entries.clone();
            (entries, all_downloads)
        };

        let mut dir_cache: HashMap<String, DiskType> = HashMap::default();
        let mut disk_types: HashMap<String, DiskType> = HashMap::default();
        for managed in &entries {
            let (id, dir) = {
                let core = managed.lock_core();
                (
                    core.manifest.id.clone(),
                    core.manifest.destination_dir.clone(),
                )
            };
            let dt = match dir_cache.get(&dir) {
                Some(&dt) => dt,
                None => {
                    let dt = dm.resolve_disk_type(Path::new(&dir)).await;
                    dir_cache.insert(dir, dt);
                    dt
                }
            };
            disk_types.insert(id, dt);
        }

        match settings.scheduler.mode {
            SchedulerMode::Traditional => {
                rebalance_traditional(&mut entries, &settings, &disk_types, max_parallel_hdd)
            }
            SchedulerMode::Automatic => {
                // Parking-lot guard is scoped so it is never held across an await.
                let mut state = self.automatic.lock();
                rebalance_automatic(
                    &entries,
                    &all_downloads,
                    &settings,
                    &mut state,
                    &disk_types,
                    max_parallel_hdd,
                );
            }
        }

        let downloading_count = all_downloads
            .iter()
            .filter(|m| m.lock_core().manifest.state == DownloadState::Downloading)
            .count();
        dm.concurrency()
            .active_http_count
            .store(downloading_count, Ordering::Release);

        let has_active = all_downloads.iter().any(|m| {
            let s = m.lock_core().manifest.state;
            s == DownloadState::Downloading
                || s == DownloadState::Queued
                || s == DownloadState::Retrying
        });
        self.has_active_tasks.store(has_active, Ordering::Release);

        persist_rebalanced(dm.db(), &all_downloads).await;
        Ok(())
    }

    /// Check the speed limit schedule and apply the matching limit (or revert to global default).
    async fn apply_speed_limit_schedule(&self, dm: &DownloadManager) {
        let settings = dm.settings_service().get().await;
        let schedule = &settings.speed_limit_schedule;
        if schedule.is_empty() {
            return;
        }

        // Get current local hour using the `time` crate
        let current_hour = match time::OffsetDateTime::now_local() {
            Ok(now) => now.hour(),
            Err(e) => {
                tracing::warn!(
                    "Failed to determine local time, falling back to global speed limit: {e}"
                );
                dm.rate_limiter().set_rate(settings.global_speed_limit_bps);
                return;
            }
        };

        let limit = matching_speed_limit(schedule, current_hour);

        match limit {
            Some(bps) => dm.rate_limiter().set_rate(bps),
            None => {
                // Re-read settings to get global_speed_limit_bps (schedule may have changed)
                let settings = dm.settings_service().get().await;
                dm.rate_limiter().set_rate(settings.global_speed_limit_bps);
            }
        }
    }
}

// ── Scheduler helper functions ───────────────────────────────────────────────

/// Resolve the speed limit that applies at `current_hour`.
///
/// Slots are half-open (`start_hour` inclusive, `end_hour` exclusive); a slot
/// with `start_hour > end_hour` wraps midnight. The first matching slot wins.
fn matching_speed_limit(schedule: &[SpeedLimitSlot], current_hour: u8) -> Option<u64> {
    schedule.iter().find_map(|slot| {
        let active = if slot.start_hour <= slot.end_hour {
            current_hour >= slot.start_hour && current_hour < slot.end_hour
        } else {
            current_hour >= slot.start_hour || current_hour < slot.end_hour
        };
        active.then_some(slot.limit_bps)
    })
}

/// Extract the hostname from a download's final_url for per-host connection limiting.
fn hostname_from_manifest(manifest: &Manifest) -> Option<String> {
    Url::parse(&manifest.final_url)
        .ok()
        .and_then(|u| u.host_str().map(|h| h.to_string()))
}

/// Computes the effective thread allocation cap for a given manifest and settings.
fn effective_allocation_cap(manifest: &Manifest, settings: &AppSettings) -> usize {
    if !manifest.supports_ranges {
        return 1;
    }

    match settings.scheduler.mode {
        SchedulerMode::Traditional => manifest
            .requested_thread_count
            .or(manifest.desired_thread_count)
            .unwrap_or(DEFAULT_FIXED_THREADS)
            .clamp(1, MAX_TRADITIONAL_THREADS),
        SchedulerMode::Automatic => {
            let desired = match manifest.thread_mode {
                ThreadMode::Fixed => manifest.requested_thread_count.unwrap_or(1),
                ThreadMode::Adaptive => manifest.desired_thread_count.unwrap_or(1),
            };
            desired.clamp(1, effective_automatic_task_cap(settings))
        }
    }
}

fn effective_automatic_task_cap(settings: &AppSettings) -> usize {
    settings.scheduler.automatic.max_threads_per_task.max(1)
}

#[cfg(test)]
mod tests;
