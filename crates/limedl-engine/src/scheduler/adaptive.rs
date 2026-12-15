//! Adaptive BBR + PCC concurrency control helpers for [`super::Scheduler`].

use std::sync::Arc;
use std::time::{Duration, Instant};

use crate::{
    bbr_pcc::{BbrPccConfig, BbrPccDecision, StepInput, effective_bandwidth_cap},
    download::ManagedDownload,
    now_ms,
    types::{AppSettings, DownloadState, ThreadMode},
};

/// Minimum elapsed time between controller throughput samples.
///
/// `Scheduler::start_scheduler_loop` also wakes on `rebalance_notify`, which can
/// fire milliseconds after a previous tick (before `MICRO_BATCH_MAX_INTERVAL`
/// flushes `downloaded_bytes`). Skipping sub-threshold wakeups without resetting
/// `last_sample_at` prevents spurious `0.0` throughput samples.
const MIN_SAMPLE_INTERVAL: Duration = Duration::from_millis(500);

/// Overclock mode: pin every adaptive, range-capable active task at `cap`.
pub(super) fn pin_overclock_targets<'a>(
    downloads: impl Iterator<Item = &'a Arc<ManagedDownload>>,
    cap: usize,
) {
    for managed in downloads {
        let mut core = managed.lock_core();
        let manifest = &mut core.manifest;
        if manifest.thread_mode == ThreadMode::Adaptive
            && manifest.state == DownloadState::Downloading
            && manifest.supports_ranges
        {
            manifest.desired_thread_count = Some(cap);
            manifest.updated_at_ms = now_ms();
        }
    }
}

struct SampledTask<'a> {
    managed: &'a Arc<ManagedDownload>,
    task_tp: f64,
    eligible: bool,
}

/// Sample throughput across all downloading tasks and run one BBR + PCC step
/// per adaptive range-capable task using the aggregated global throughput.
pub(super) fn update_all_adaptive<'a>(
    downloads: impl Iterator<Item = &'a Arc<ManagedDownload>>,
    settings: &AppSettings,
    active_rate_limit_bps: u64,
    adaptive_cap: usize,
    min_threads: usize,
) {
    let now = Instant::now();
    let mut sampled = Vec::new();
    let mut global_tp = 0.0_f64;

    for managed in downloads {
        let core = managed.lock_core();
        if core.manifest.state != DownloadState::Downloading {
            continue;
        }
        let mut ctrl = managed.lock_controller();
        if let Some(last_at) = ctrl.last_sample_at
            && now.duration_since(last_at) < MIN_SAMPLE_INTERVAL
        {
            if let Some(tp) = ctrl.last_throughput {
                global_tp += tp;
            }
            continue;
        }

        let delta_tp = ctrl.sample_throughput(core.manifest.downloaded_bytes, now);
        let tracker_tp = core
            .speed_tracker
            .is_initialized()
            .then(|| core.speed_tracker.current_speed(now))
            .flatten();
        let has_sample = tracker_tp.is_some() || delta_tp.is_some() || ctrl.recent_penalty;
        let task_tp = tracker_tp.or(delta_tp).unwrap_or(0.0);
        if has_sample {
            global_tp += task_tp;
        }

        let adaptive_range =
            core.manifest.thread_mode == ThreadMode::Adaptive && core.manifest.supports_ranges;
        sampled.push(SampledTask {
            managed,
            task_tp,
            eligible: has_sample && adaptive_range,
        });
    }

    let effective_cap_bps = effective_bandwidth_cap(
        settings.scheduler.automatic.downstream_bandwidth_bps,
        active_rate_limit_bps,
    );

    for item in sampled {
        if item.eligible {
            apply_step(
                item.managed,
                settings,
                adaptive_cap,
                min_threads,
                item.task_tp,
                global_tp,
                effective_cap_bps,
                now,
            );
        }
    }
}

/// Run one BBR + PCC control step for a single download (used directly by unit tests).
#[cfg(test)]
pub(super) fn update_one_adaptive(
    managed: &Arc<ManagedDownload>,
    settings: &AppSettings,
    adaptive_cap: usize,
    min_threads: usize,
    effective_cap_bps: Option<f64>,
) {
    let now = Instant::now();
    let (task_tp, eligible) = {
        let core = managed.lock_core();
        if core.manifest.thread_mode != ThreadMode::Adaptive
            || core.manifest.state != DownloadState::Downloading
            || !core.manifest.supports_ranges
        {
            return;
        }
        let mut ctrl = managed.lock_controller();
        if let Some(last_at) = ctrl.last_sample_at
            && now.duration_since(last_at) < MIN_SAMPLE_INTERVAL
        {
            return;
        }
        let delta_tp = ctrl.sample_throughput(core.manifest.downloaded_bytes, now);
        let tracker_tp = core
            .speed_tracker
            .is_initialized()
            .then(|| core.speed_tracker.current_speed(now))
            .flatten();
        let has_sample = tracker_tp.is_some() || delta_tp.is_some() || ctrl.recent_penalty;
        (tracker_tp.or(delta_tp).unwrap_or(0.0), has_sample)
    };
    if eligible {
        apply_step(
            managed,
            settings,
            adaptive_cap,
            min_threads,
            task_tp,
            task_tp,
            effective_cap_bps,
            now,
        );
    }
}

/// Takes the `core` lock first and the `controller` lock second, matching every
/// other scheduler path — do not reverse the order.
#[allow(clippy::too_many_arguments)]
fn apply_step(
    managed: &Arc<ManagedDownload>,
    settings: &AppSettings,
    adaptive_cap: usize,
    min_threads: usize,
    task_tp: f64,
    global_tp: f64,
    effective_cap_bps: Option<f64>,
    now: Instant,
) {
    let mut core = managed.lock_core();
    let manifest = &mut core.manifest;
    if manifest.thread_mode != ThreadMode::Adaptive
        || manifest.state != DownloadState::Downloading
        || !manifest.supports_ranges
    {
        return;
    }

    let profile = manifest
        .adaptive_profile_snapshot
        .unwrap_or(settings.scheduler.automatic.adaptive_profile);
    let config = BbrPccConfig::from_settings(settings, profile);
    let desired = manifest.desired_thread_count.unwrap_or(1).max(1);
    let allocated = manifest.allocated_thread_count.unwrap_or(0);
    let remaining_chunks = manifest.chunks.iter().filter(|c| !c.completed).count();

    let mut ctrl = managed.lock_controller();
    let decision = ctrl.step(StepInput {
        now,
        task_tp,
        global_tp,
        desired,
        allocated,
        active_workers: managed.active_worker_count(),
        min_threads: min_threads.max(1),
        max_threads: adaptive_cap.max(1),
        remaining_chunks,
        effective_cap_bps,
        config,
    });

    if let BbrPccDecision::SetThreads(next) = decision {
        manifest.desired_thread_count = Some(next);
        manifest.updated_at_ms = now_ms();
    }
}
