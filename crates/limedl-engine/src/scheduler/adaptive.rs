//! Adaptive AIMD concurrency control helpers for [`super::Scheduler`].

use std::sync::Arc;
use std::time::{Duration, Instant};

use crate::{
    aimd::{self, AimdState, Direction},
    download::ManagedDownload,
    manifest::Manifest,
    now_ms,
    types::{AdaptiveProfile, AppSettings, DownloadState, ThreadMode},
};

/// Track thread-count direction changes for oscillation detection.
/// An oscillation is detected when the direction flips ≥3 consecutive times.
pub(super) fn track_direction(aimd: &mut AimdState, dir: Direction) {
    match aimd.last_direction {
        Some(prev) if prev != dir => {
            aimd.oscillation_count = aimd.oscillation_count.saturating_add(1);
        }
        Some(_) => {
            aimd.oscillation_count = 0;
        }
        None => {
            // First direction — not a flip, just record it
        }
    }
    aimd.last_direction = Some(dir);
}

/// Check for oscillation (≥3 consecutive direction flips) and apply hysteresis lock.
pub(super) fn check_oscillation(
    aimd: &mut AimdState,
    manifest: &mut Manifest,
    current: usize,
    min_threads: usize,
    now: Instant,
    thresholds: &AdaptiveThresholds,
) {
    if aimd.oscillation_count >= thresholds.oscillation_threshold {
        let lock_target = if thresholds.is_expert {
            ((current as f64) * thresholds.decrease_factor).ceil() as usize
        } else {
            ((current as f64) * 0.7).ceil() as usize
        };
        manifest.desired_thread_count = Some(lock_target.max(min_threads));
        manifest.updated_at_ms = now_ms();
        aimd.hysteresis_lock_until =
            Some(now + thresholds.cooldown * thresholds.hysteresis_multiplier);
        aimd.consecutive_good_samples = 0;
        aimd.consecutive_bad_samples = 0;
        aimd.oscillation_count = 0;
        aimd.stable_cycles = 0;
        aimd.is_probing_up = false;
        aimd.probe_pre_throughput = None;
    }
}

/// AIMD thresholds derived from the adaptive profile.
pub(super) struct AdaptiveThresholds {
    pub(super) profile: AdaptiveProfile,
    pub(super) degrade: f64,
    pub(super) increase: f64,
    pub(super) severe_drop: f64,
    pub(super) samples_needed: u32,
    pub(super) cooldown: Duration,
    pub(super) probe_stable_cycles: u32,
    pub(super) decrease_factor: f64,
    pub(super) step_ratio: f64,
    pub(super) oscillation_threshold: u32,
    pub(super) hysteresis_multiplier: u32,
    pub(super) is_expert: bool,
}

impl AdaptiveThresholds {
    pub(super) fn from_settings(settings: &AppSettings, profile: AdaptiveProfile) -> Self {
        if settings.scheduler.expert_mode {
            let exp = &settings.scheduler.expert;
            let degrade = if exp.aimd_degrade_threshold > 0.50 {
                (1.0 - exp.aimd_degrade_threshold).max(0.01)
            } else {
                exp.aimd_degrade_threshold
            };
            let increase = if exp.aimd_increase_threshold >= 1.0 {
                exp.aimd_increase_threshold - 1.0
            } else if exp.aimd_increase_threshold > 0.50 {
                (1.0 - exp.aimd_increase_threshold).max(0.01)
            } else {
                exp.aimd_increase_threshold
            };
            Self {
                profile,
                degrade,
                increase,
                severe_drop: exp.aimd_severe_drop_threshold,
                samples_needed: exp.aimd_samples_needed,
                cooldown: Duration::from_secs(exp.aimd_cooldown_secs),
                probe_stable_cycles: exp.aimd_probe_stable_cycles,
                decrease_factor: exp.aimd_decrease_factor,
                step_ratio: exp.aimd_step_ratio,
                oscillation_threshold: exp.aimd_oscillation_threshold,
                hysteresis_multiplier: exp.aimd_hysteresis_multiplier,
                is_expert: true,
            }
        } else {
            let (degrade, increase, samples_needed, probe_stable_cycles) = match profile {
                AdaptiveProfile::Conservative => (0.18, 0.08, 2, 3),
                AdaptiveProfile::Balanced => (0.16, 0.04, 1, 2),
                AdaptiveProfile::Aggressive => (0.20, 0.03, 1, 2),
            };
            let (decrease_factor, step_ratio) = match profile {
                AdaptiveProfile::Conservative => (0.7, 0.0),
                AdaptiveProfile::Balanced => (0.5, 0.25),
                AdaptiveProfile::Aggressive => (0.5, 0.3333333333333333),
            };
            Self {
                profile,
                degrade,
                increase,
                severe_drop: 0.50,
                samples_needed,
                cooldown: aimd::cooldown_for_profile(profile),
                probe_stable_cycles,
                decrease_factor,
                step_ratio,
                oscillation_threshold: 3,
                hysteresis_multiplier: 4,
                is_expert: false,
            }
        }
    }
}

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

/// Minimum elapsed time between AIMD throughput samples.
///
/// `Scheduler::start_scheduler_loop` also wakes on `rebalance_notify`, which can
/// fire milliseconds after a previous tick (before `MICRO_BATCH_MAX_INTERVAL`
/// flushes `downloaded_bytes`). Skipping sub-threshold wakeups without resetting
/// `last_sample_at` prevents spurious `0.0` throughput samples from triggering
/// `is_severe_drop`.
const MIN_AIMD_SAMPLE_INTERVAL: Duration = Duration::from_millis(500);

/// Run one AIMD decision step for a single download.
///
/// Takes the `core` lock first and the `aimd` lock second, matching every other
/// scheduler path — do not reverse the order.
pub(super) fn update_one_adaptive(
    managed: &Arc<ManagedDownload>,
    settings: &AppSettings,
    adaptive_cap: usize,
    min_threads: usize,
) {
    let mut core = managed.lock_core();
    let manifest = &mut core.manifest;
    if manifest.thread_mode != ThreadMode::Adaptive
        || manifest.state != DownloadState::Downloading
        || !manifest.supports_ranges
    {
        return;
    }

    let mut aimd = managed.lock_aimd();
    let now = Instant::now();
    if let Some(last_at) = aimd.last_sample_at
        && now.duration_since(last_at) < MIN_AIMD_SAMPLE_INTERVAL
    {
        return;
    }
    let throughput = aimd
        .sample_throughput(manifest.downloaded_bytes, now)
        .unwrap_or_else(|| {
            manifest
                .allocated_thread_count
                .unwrap_or(0)
                .saturating_mul(1) as f64
        });

    let current = manifest.desired_thread_count.unwrap_or(1).max(1);
    let profile = manifest
        .adaptive_profile_snapshot
        .unwrap_or(settings.scheduler.automatic.adaptive_profile);

    if aimd_in_cooldown(&mut aimd, now) {
        return;
    }

    // ── Hysteresis lock: suspend AIMD decisions during oscillation recovery ──
    if hysteresis_skips_decision(&mut aimd, now, throughput) {
        return;
    }

    // ── Settling period: suspend decisions right after thread changes ──
    if aimd_in_settling(&mut aimd, now, throughput) {
        return;
    }

    let thresholds = AdaptiveThresholds::from_settings(settings, profile);

    // ── Probing verification: evaluate outcome of a previous upward probe ──
    if aimd.is_probing_up {
        evaluate_probing_up(
            &mut aimd,
            manifest,
            min_threads,
            now,
            throughput,
            &thresholds,
        );
        return;
    }

    let throughput_drop = aimd
        .last_throughput
        .is_some_and(|last| last > 0.0 && throughput < last * (1.0 - thresholds.degrade));

    let is_severe_drop = aimd
        .last_throughput
        .is_some_and(|last| last > 0.0 && throughput < last * thresholds.severe_drop);

    let needed_bad_samples = if thresholds.is_expert {
        thresholds.samples_needed
    } else {
        2
    };

    let effective_min = min_threads.max(1);
    let can_decrease = current > effective_min;
    let degradation_confirmed = if throughput_drop {
        aimd.consecutive_bad_samples = aimd.consecutive_bad_samples.saturating_add(1);
        if can_decrease || throughput <= 0.0 {
            aimd.stable_cycles = 0;
        }
        is_severe_drop || aimd.consecutive_bad_samples >= needed_bad_samples || aimd.recent_penalty
    } else {
        aimd.consecutive_bad_samples = 0;
        false
    };

    let should_decrease = can_decrease
        && match profile {
            AdaptiveProfile::Conservative => aimd.recent_penalty || degradation_confirmed,
            AdaptiveProfile::Balanced | AdaptiveProfile::Aggressive => degradation_confirmed,
        };

    if should_decrease {
        apply_decrease(
            &mut aimd,
            manifest,
            current,
            min_threads,
            now,
            throughput,
            &thresholds,
        );
        return;
    }

    let changed_up = maybe_increase(
        &mut aimd,
        manifest,
        adaptive_cap,
        throughput,
        &thresholds,
        now,
    );

    if !changed_up {
        aimd.last_throughput = Some(throughput);
    }
    aimd.recent_penalty = false;
    aimd.record_sample(throughput);

    // ── Oscillation tracking (AI = Up) ──
    if changed_up {
        track_direction(&mut aimd, Direction::Up);
        check_oscillation(&mut aimd, manifest, current, min_threads, now, &thresholds);
    }
}

/// Evaluate the outcome of an active upward probe once allocation has caught up
/// and the warmup settling window has elapsed.
fn evaluate_probing_up(
    aimd: &mut AimdState,
    manifest: &mut Manifest,
    min_threads: usize,
    now: Instant,
    throughput: f64,
    thresholds: &AdaptiveThresholds,
) {
    let current = manifest.desired_thread_count.unwrap_or(1).max(1);
    let allocated = manifest.allocated_thread_count.unwrap_or(0);
    if allocated != current {
        // Wait until the allocation catches up with the target, and arm a
        // settling window so newly spawned workers can warm up before evaluation.
        aimd.settling_until = Some(now + thresholds.cooldown);
        aimd.record_sample(throughput);
        return;
    }

    let pre_throughput = aimd.probe_pre_throughput.unwrap_or(0.0);
    let pre_threads = aimd.probe_pre_threads;
    let improved =
        pre_throughput > 0.0 && throughput >= pre_throughput * (1.0 + thresholds.increase);
    aimd.is_probing_up = false;
    aimd.probe_pre_throughput = None;

    if improved {
        // Probe succeeded: retain higher concurrency
        aimd.last_throughput = Some(throughput);
        aimd.stable_cycles = 0;
        aimd.consecutive_bad_samples = 0;
        aimd.recent_penalty = false;
        aimd.record_sample(throughput);
        track_direction(aimd, Direction::Up);
        check_oscillation(aimd, manifest, current, min_threads, now, thresholds);
        return;
    }

    // Probe did not yield throughput gain: rollback to pre-probe threads
    let rollback_target = pre_threads.max(min_threads);
    manifest.desired_thread_count = Some(rollback_target);
    manifest.updated_at_ms = now_ms();
    aimd.cooldown_until = Some(now + thresholds.cooldown * 2);
    aimd.settling_until = Some(now + thresholds.cooldown);
    aimd.last_throughput = Some(pre_throughput.max(throughput));
    aimd.stable_cycles = 0;
    aimd.consecutive_bad_samples = 0;
    aimd.recent_penalty = false;
    aimd.record_sample(throughput);
    track_direction(aimd, Direction::Down);
    check_oscillation(
        aimd,
        manifest,
        rollback_target,
        min_threads,
        now,
        thresholds,
    );
}

/// While a penalty cooldown is active, clear the penalty flag and skip the
/// decision; returns `true` when the caller must return early.
pub(super) fn aimd_in_cooldown(aimd: &mut AimdState, now: Instant) -> bool {
    if let Some(cooldown_until) = aimd.cooldown_until
        && now < cooldown_until
    {
        aimd.recent_penalty = false;
        return true;
    }
    false
}

/// During the hysteresis lock, keep recording throughput and skip decisions;
/// once it expires, clear the lock. Returns `true` when the caller must return.
pub(super) fn hysteresis_skips_decision(
    aimd: &mut AimdState,
    now: Instant,
    throughput: f64,
) -> bool {
    if let Some(lock_until) = aimd.hysteresis_lock_until {
        if now < lock_until {
            aimd.last_throughput = Some(throughput);
            aimd.record_sample(throughput);
            return true;
        }
        aimd.hysteresis_lock_until = None;
        aimd.oscillation_count = 0;
    }
    false
}

/// While a settling period is active, record throughput samples and skip decisions;
/// once it expires, establish a fresh throughput baseline.
pub(super) fn aimd_in_settling(aimd: &mut AimdState, now: Instant, throughput: f64) -> bool {
    if let Some(settling_until) = aimd.settling_until {
        if now < settling_until {
            aimd.record_sample(throughput);
            return true;
        }
        aimd.settling_until = None;
        if aimd.last_throughput.is_none() && throughput > 0.0 {
            aimd.last_throughput = Some(throughput);
        }
    }
    false
}

/// Apply a decrease decision and run the Down-side oscillation tracking.
pub(super) fn apply_decrease(
    aimd: &mut AimdState,
    manifest: &mut Manifest,
    current: usize,
    min_threads: usize,
    now: Instant,
    throughput: f64,
    thresholds: &AdaptiveThresholds,
) {
    let reduced = if thresholds.is_expert {
        ((current as f64) * thresholds.decrease_factor).ceil() as usize
    } else {
        aimd::reduce_threads(current, thresholds.profile, min_threads)
    };
    manifest.desired_thread_count = Some(reduced.max(min_threads.max(1)));
    manifest.updated_at_ms = now_ms();
    aimd.cooldown_until = Some(now + thresholds.cooldown);
    aimd.settling_until = Some(now + thresholds.cooldown);
    aimd.last_throughput = None;
    aimd.consecutive_good_samples = 0;
    aimd.consecutive_bad_samples = 0;
    aimd.stable_cycles = 0;
    aimd.is_probing_up = false;
    aimd.probe_pre_throughput = None;
    aimd.recent_penalty = false;
    aimd.record_sample(throughput);
    // ── Oscillation tracking (MD = Down) ──
    track_direction(aimd, Direction::Down);
    check_oscillation(aimd, manifest, current, min_threads, now, thresholds);
}

pub(super) fn calculate_increase_step(current: usize, thresholds: &AdaptiveThresholds) -> usize {
    if thresholds.is_expert {
        if thresholds.step_ratio > 0.0 {
            ((current as f64) * thresholds.step_ratio).ceil() as usize
        } else {
            1usize
        }
    } else {
        match thresholds.profile {
            AdaptiveProfile::Conservative => 1usize,
            AdaptiveProfile::Balanced => (current / 4).max(1),
            AdaptiveProfile::Aggressive => (current / 3).max(1),
        }
    }
}

/// Apply the up-side AIMD step when allocation caught up with the target,
/// or initiate proactive probing when transfer is stable.
///
/// Returns `true` when the target was raised (drives the Up oscillation track).
pub(super) fn maybe_increase(
    aimd: &mut AimdState,
    manifest: &mut Manifest,
    adaptive_cap: usize,
    throughput: f64,
    thresholds: &AdaptiveThresholds,
    now: Instant,
) -> bool {
    let current = manifest.desired_thread_count.unwrap_or(1).max(1);
    let allocated = manifest.allocated_thread_count.unwrap_or(0);

    if allocated != current {
        return false;
    }

    if current >= adaptive_cap {
        return false;
    }

    // Path 1: Throughput improved significantly over last throughput
    let throughput_improved = match aimd.last_throughput {
        Some(last) if last > 0.0 => throughput >= last * (1.0 + thresholds.increase),
        _ => false,
    };

    if throughput_improved {
        aimd.consecutive_good_samples = aimd.consecutive_good_samples.saturating_add(1);
        aimd.consecutive_bad_samples = 0;
        if aimd.consecutive_good_samples >= thresholds.samples_needed {
            let step = calculate_increase_step(current, thresholds);
            let next = (current + step).min(adaptive_cap.max(1));
            if next > current {
                manifest.desired_thread_count = Some(next);
                manifest.updated_at_ms = now_ms();
                aimd.settling_until = Some(now + thresholds.cooldown);
                aimd.last_throughput = None;
                aimd.consecutive_good_samples = 0;
                aimd.stable_cycles = 0;
                return true;
            }
        }
    } else {
        aimd.consecutive_good_samples = 0;
    }

    // Path 2: Anti-deadlock proactive probing when steady
    aimd.stable_cycles = aimd.stable_cycles.saturating_add(1);
    if aimd.stable_cycles >= thresholds.probe_stable_cycles {
        let step = calculate_increase_step(current, thresholds);
        let next = (current + step).min(adaptive_cap.max(1));
        if next > current {
            manifest.desired_thread_count = Some(next);
            manifest.updated_at_ms = now_ms();
            aimd.is_probing_up = true;
            aimd.probe_pre_throughput = Some(throughput);
            aimd.probe_pre_threads = current;
            aimd.settling_until = Some(now + thresholds.cooldown);
            aimd.last_throughput = None;
            aimd.stable_cycles = 0;
            aimd.consecutive_good_samples = 0;
            return true;
        }
    }

    false
}
