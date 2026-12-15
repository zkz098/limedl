//! BBR-style state machine + PCC utility concurrency controller.
//!
//! Replaces AIMD sawtooth probing with bounded bottleneck-bandwidth estimation
//! (`BbrPccPhase::Startup` / `Drain` / `Cruise` / `Reprobe`) and marginal-utility
//! gating (`compare_pcc_utility`), minimizing active threads while saturating the
//! effective bandwidth cap.

use std::time::{Duration, Instant};

pub use super::types::AdaptiveProfile;
use super::types::AppSettings;

/// Phase of the BBR + PCC concurrency controller.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum BbrPccPhase {
    #[default]
    Startup,
    Drain,
    Cruise,
    Reprobe(ProbeDirection),
}

/// Direction of a periodic calibration probe from [`BbrPccPhase::Cruise`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProbeDirection {
    Down,
    Up,
}

/// Decision emitted by [`BbrPccState::step`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BbrPccDecision {
    Hold,
    SetThreads(usize),
}

/// Effective thresholds & timings for one controller step.
#[derive(Debug, Clone, Copy)]
pub struct BbrPccConfig {
    pub target_utilization: f64,
    pub low_utilization_ratio: f64,
    pub cost_per_thread: f64,
    pub settling_duration: Duration,
    pub drain_stable_duration: Duration,
    pub cruise_reprobe_base: Duration,
}

impl BbrPccConfig {
    /// Resolve controller parameters from `AppSettings` and the task's `AdaptiveProfile`.
    pub fn from_settings(settings: &AppSettings, profile: AdaptiveProfile) -> Self {
        if settings.scheduler.expert_mode {
            let exp = &settings.scheduler.expert;
            let target = exp.bbr_target_utilization.clamp(0.50, 0.99);
            Self {
                target_utilization: target,
                low_utilization_ratio: (target - 0.08).max(0.50),
                cost_per_thread: exp.pcc_utility_cost_per_thread.clamp(0.005, 0.25),
                settling_duration: Duration::from_secs(exp.bbr_settling_secs.clamp(1, 30)),
                drain_stable_duration: Duration::from_secs(exp.bbr_drain_stable_secs.clamp(2, 60)),
                cruise_reprobe_base: Duration::from_secs(exp.bbr_cruise_reprobe_secs.clamp(5, 300)),
            }
        } else {
            let (target, cost, settle, drain_stable, reprobe) = match profile {
                AdaptiveProfile::Conservative => (0.86, 0.05, 3, 4, 45),
                AdaptiveProfile::Balanced => (0.90, 0.03, 2, 6, 30),
                AdaptiveProfile::Aggressive => (0.93, 0.015, 1, 8, 20),
            };
            Self {
                target_utilization: target,
                low_utilization_ratio: (target - 0.08).max(0.50),
                cost_per_thread: cost,
                settling_duration: Duration::from_secs(settle),
                drain_stable_duration: Duration::from_secs(drain_stable),
                cruise_reprobe_base: Duration::from_secs(reprobe),
            }
        }
    }
}

/// Snapshot of runtime inputs supplied to [`BbrPccState::step`].
#[derive(Debug, Clone, Copy)]
pub struct StepInput {
    pub now: Instant,
    pub task_tp: f64,
    pub global_tp: f64,
    pub desired: usize,
    pub allocated: usize,
    pub active_workers: usize,
    pub min_threads: usize,
    pub max_threads: usize,
    pub remaining_chunks: usize,
    pub effective_cap_bps: Option<f64>,
    pub config: BbrPccConfig,
}

/// Per-download BBR + PCC controller state.
#[derive(Debug, Default)]
pub struct BbrPccState {
    pub phase: BbrPccPhase,
    pub last_sample_bytes: u64,
    pub last_sample_at: Option<Instant>,
    pub last_throughput: Option<f64>,
    pub btl_bw: f64,
    pub peak_throughput: f64,
    pub throughput_sample_count: u32,
    pub throughput_sum: f64,
    pub recent_penalty: bool,
    pub penalty_count: u32,
    pub settling_until: Option<Instant>,
    pub drain_ready_at: Option<Instant>,
    pub next_reprobe_at: Option<Instant>,
    pub reprobe_backoff_exp: u32,
    pub baseline_throughput: Option<f64>,
    pub baseline_threads: usize,
    pub cruise_anchor_throughput: Option<f64>,
    pub low_water_streak: u32,
    pub probe_up_tried_in_cruise: bool,
    pub probe_was_saturated: bool,
    pub allocation_wait_since: Option<Instant>,
}

impl BbrPccState {
    /// Construct an initial controller state for a newly started or restored task.
    pub fn initial(_profile: Option<AdaptiveProfile>, _desired: Option<usize>) -> Self {
        Self::default()
    }

    /// Sample delta throughput from cumulative `downloaded_bytes` since the previous sample.
    pub fn sample_throughput(&mut self, downloaded_bytes: u64, now: Instant) -> Option<f64> {
        let throughput = match self.last_sample_at {
            Some(last_at) => {
                let elapsed = now.duration_since(last_at).as_secs_f64();
                if elapsed > 0.0 {
                    Some(downloaded_bytes.saturating_sub(self.last_sample_bytes) as f64 / elapsed)
                } else {
                    None
                }
            }
            None => None,
        };

        self.last_sample_bytes = downloaded_bytes;
        self.last_sample_at = Some(now);
        throughput
    }

    /// Record a positive finite throughput observation for telemetry and bottleneck tracking.
    pub fn record_sample(&mut self, throughput: f64) {
        if throughput <= 0.0 || !throughput.is_finite() {
            return;
        }

        self.throughput_sample_count = self.throughput_sample_count.saturating_add(1);
        self.throughput_sum += throughput;
        self.peak_throughput = self.peak_throughput.max(throughput);
        self.btl_bw = self.btl_bw.max(throughput);
    }

    /// Run one BBR + PCC control step and return the thread-count decision.
    pub fn step(&mut self, mut input: StepInput) -> BbrPccDecision {
        input.min_threads = input.min_threads.max(1);
        input.max_threads = input.max_threads.max(input.min_threads);
        input.desired = input.desired.clamp(1, input.max_threads);

        if let Some(decision) = self.handle_penalty(&input) {
            return decision;
        }

        // Do not alter target concurrency when remaining chunks cannot fill it.
        if input.remaining_chunks > 0 && input.remaining_chunks < input.desired {
            self.record_sample(input.task_tp);
            self.last_throughput = Some(input.task_tp);
            return BbrPccDecision::Hold;
        }

        if let Some(until) = self.settling_until {
            if input.now < until {
                self.record_sample(input.task_tp);
                return BbrPccDecision::Hold;
            }
            self.settling_until = None;
        }

        if self.waiting_for_worker_convergence(&input) {
            self.record_sample(input.task_tp);
            return BbrPccDecision::Hold;
        }

        self.record_sample(input.task_tp);
        let decision = match self.phase {
            BbrPccPhase::Startup => self.step_startup(&input),
            BbrPccPhase::Drain => self.step_drain(&input),
            BbrPccPhase::Reprobe(ProbeDirection::Down) => self.step_reprobe_down(&input),
            BbrPccPhase::Reprobe(ProbeDirection::Up) => self.step_reprobe_up(&input),
            BbrPccPhase::Cruise => self.step_cruise(&input),
        };
        self.last_throughput = Some(input.task_tp);
        decision
    }

    fn handle_penalty(&mut self, input: &StepInput) -> Option<BbrPccDecision> {
        if !self.recent_penalty {
            return None;
        }
        self.recent_penalty = false;
        self.baseline_throughput = None;
        self.allocation_wait_since = None;
        self.low_water_streak = 0;

        if input.desired <= input.min_threads {
            return None;
        }

        let reduced = ((input.desired as f64) * 0.7)
            .floor()
            .max(input.min_threads as f64) as usize;
        let next = reduced
            .min(input.desired.saturating_sub(1))
            .max(input.min_threads);
        self.enter_cruise(
            input.now,
            Some(input.task_tp),
            input.config.cruise_reprobe_base,
        );
        self.settling_until = Some(input.now + input.config.settling_duration * 2);
        self.last_throughput = Some(input.task_tp);
        Some(BbrPccDecision::SetThreads(next))
    }

    fn waiting_for_worker_convergence(&mut self, input: &StepInput) -> bool {
        if input.allocated != input.desired {
            if matches!(self.phase, BbrPccPhase::Reprobe(_)) || self.baseline_throughput.is_some() {
                self.settling_until = Some(input.now + input.config.settling_duration);
            }
            self.allocation_wait_since = None;
            return true;
        }

        if input.active_workers > 0 && input.active_workers != input.allocated {
            let max_wait = input.config.settling_duration * 2;
            let start = *self.allocation_wait_since.get_or_insert(input.now);
            if input.now.duration_since(start) < max_wait {
                return true;
            }
        }
        self.allocation_wait_since = None;
        false
    }

    fn step_startup(&mut self, input: &StepInput) -> BbrPccDecision {
        let saturated = is_saturated(input.global_tp, input.effective_cap_bps, &input.config);

        if let Some(base_tp) = self.baseline_throughput.take() {
            let base_n = self.baseline_threads.max(1);
            if saturated {
                self.enter_drain(input.now, &input.config);
                return BbrPccDecision::Hold;
            }
            let (u_new, u_base) = compare_pcc_utility(
                base_tp,
                base_n,
                input.task_tp,
                input.desired,
                input.effective_cap_bps,
                input.config.cost_per_thread,
            );
            if u_new <= u_base {
                let rollback = base_n.clamp(input.min_threads, input.max_threads);
                self.enter_drain(input.now, &input.config);
                self.settling_until = Some(input.now + input.config.settling_duration);
                return BbrPccDecision::SetThreads(rollback);
            }
        }

        if saturated || input.desired >= input.max_threads {
            self.enter_drain(input.now, &input.config);
            return BbrPccDecision::Hold;
        }

        let next = self.compute_startup_next(input);
        if next <= input.desired {
            self.enter_drain(input.now, &input.config);
            return BbrPccDecision::Hold;
        }

        self.baseline_throughput = Some(input.task_tp);
        self.baseline_threads = input.desired;
        self.settling_until = Some(input.now + input.config.settling_duration);
        BbrPccDecision::SetThreads(next)
    }

    fn compute_startup_next(&self, input: &StepInput) -> usize {
        if let Some(cap) = input.effective_cap_bps
            && cap > 0.0
            && input.task_tp > 0.0
        {
            let per_thread = input.task_tp / input.desired as f64;
            let headroom = (cap * input.config.target_utilization - input.global_tp).max(0.0);
            let est_add = (headroom / per_thread).ceil() as usize;
            let step = est_add.clamp(1, input.desired.max(1));
            (input.desired + step).min(input.max_threads)
        } else {
            (input.desired * 2)
                .max(input.desired + 1)
                .min(input.max_threads)
        }
    }

    fn step_drain(&mut self, input: &StepInput) -> BbrPccDecision {
        if input.desired <= input.min_threads {
            self.enter_cruise(
                input.now,
                Some(input.task_tp),
                input.config.cruise_reprobe_base,
            );
            return BbrPccDecision::Hold;
        }

        if is_below_low_water(input.global_tp, input.effective_cap_bps, &input.config) {
            self.drain_ready_at = None;
            self.phase = BbrPccPhase::Startup;
            return BbrPccDecision::Hold;
        }

        let ready_at = match self.drain_ready_at {
            Some(at) => at,
            None => {
                self.drain_ready_at = Some(input.now + input.config.drain_stable_duration);
                return BbrPccDecision::Hold;
            }
        };
        if input.now < ready_at {
            return BbrPccDecision::Hold;
        }

        let step = if input.desired >= input.min_threads + 6 {
            2
        } else {
            1
        };
        let next = input.desired.saturating_sub(step).max(input.min_threads);
        self.start_reprobe_down(input.now, input.task_tp, input.desired, next, &input.config)
    }

    fn step_reprobe_down(&mut self, input: &StepInput) -> BbrPccDecision {
        let base_tp = self.baseline_throughput.take().unwrap_or(input.task_tp);
        let base_n = self.baseline_threads.max(1);
        let saturated = is_saturated(input.global_tp, input.effective_cap_bps, &input.config);
        let (u_new, u_base) = compare_pcc_utility(
            base_tp,
            base_n,
            input.task_tp,
            input.desired,
            input.effective_cap_bps,
            input.config.cost_per_thread,
        );
        let accepted = (input.task_tp > 0.0 || base_tp <= 0.0) && (saturated || u_new >= u_base);

        if accepted {
            self.reprobe_backoff_exp = 0;
            if input.desired > input.min_threads {
                self.enter_drain(input.now, &input.config);
            } else {
                self.enter_cruise(
                    input.now,
                    Some(input.task_tp),
                    input.config.cruise_reprobe_base,
                );
            }
            return BbrPccDecision::Hold;
        }

        let restore = base_n.clamp(input.min_threads, input.max_threads);
        let interval = self.advance_reprobe_interval(&input.config);
        self.enter_cruise(input.now, Some(base_tp.max(input.task_tp)), interval);
        self.settling_until = Some(input.now + input.config.settling_duration);
        BbrPccDecision::SetThreads(restore)
    }

    fn step_reprobe_up(&mut self, input: &StepInput) -> BbrPccDecision {
        let base_tp = self.baseline_throughput.take().unwrap_or(0.0);
        let base_n = self.baseline_threads.max(1);
        let saturated = is_saturated(input.global_tp, input.effective_cap_bps, &input.config);
        let (u_new, u_base) = compare_pcc_utility(
            base_tp,
            base_n,
            input.task_tp,
            input.desired,
            input.effective_cap_bps,
            input.config.cost_per_thread,
        );
        let accepted = u_new > u_base && !self.probe_was_saturated;
        self.probe_was_saturated = false;

        if accepted {
            self.reprobe_backoff_exp = 0;
            self.probe_up_tried_in_cruise = false;
            if saturated {
                self.enter_cruise(
                    input.now,
                    Some(input.task_tp),
                    input.config.cruise_reprobe_base,
                );
            } else {
                self.phase = BbrPccPhase::Startup;
            }
            return BbrPccDecision::Hold;
        }

        let rollback = base_n.clamp(input.min_threads, input.max_threads);
        let interval = self.advance_reprobe_interval(&input.config);
        self.enter_cruise(input.now, Some(base_tp.max(input.task_tp)), interval);
        self.probe_up_tried_in_cruise = true;
        self.settling_until = Some(input.now + input.config.settling_duration);
        BbrPccDecision::SetThreads(rollback)
    }

    fn step_cruise(&mut self, input: &StepInput) -> BbrPccDecision {
        let saturated = is_saturated(input.global_tp, input.effective_cap_bps, &input.config);

        if let Some(decision) = self.check_cruise_degradation(input) {
            return decision;
        }

        let Some(next_at) = self.next_reprobe_at else {
            self.next_reprobe_at = Some(input.now + input.config.cruise_reprobe_base);
            return BbrPccDecision::Hold;
        };
        if input.now < next_at {
            return BbrPccDecision::Hold;
        }

        if saturated {
            if input.desired > input.min_threads {
                return self.start_reprobe_down(
                    input.now,
                    input.task_tp,
                    input.desired,
                    input.desired - 1,
                    &input.config,
                );
            }
            self.next_reprobe_at = Some(input.now + input.config.cruise_reprobe_base);
            return BbrPccDecision::Hold;
        }

        if !self.probe_up_tried_in_cruise && input.desired < input.max_threads {
            return self.start_reprobe_up(
                input.now,
                input.task_tp,
                input.desired,
                input.max_threads,
                saturated,
                &input.config,
            );
        }

        if input.desired > input.min_threads {
            self.probe_up_tried_in_cruise = false;
            return self.start_reprobe_down(
                input.now,
                input.task_tp,
                input.desired,
                input.desired - 1,
                &input.config,
            );
        }

        self.probe_up_tried_in_cruise = false;
        self.next_reprobe_at = Some(input.now + input.config.cruise_reprobe_base);
        BbrPccDecision::Hold
    }

    fn check_cruise_degradation(&mut self, input: &StepInput) -> Option<BbrPccDecision> {
        if input.effective_cap_bps.is_some() {
            return self.check_bounded_cruise_degradation(input);
        }
        self.check_unbounded_cruise_degradation(input)
    }

    fn check_bounded_cruise_degradation(&mut self, input: &StepInput) -> Option<BbrPccDecision> {
        if is_below_low_water(input.global_tp, input.effective_cap_bps, &input.config)
            && input.desired < input.max_threads
        {
            self.low_water_streak = self.low_water_streak.saturating_add(1);
            if self.low_water_streak >= 2 {
                self.low_water_streak = 0;
                self.phase = BbrPccPhase::Startup;
                return Some(BbrPccDecision::Hold);
            }
        } else {
            self.low_water_streak = 0;
        }
        None
    }

    fn check_unbounded_cruise_degradation(&mut self, input: &StepInput) -> Option<BbrPccDecision> {
        let Some(anchor) = self.cruise_anchor_throughput else {
            if input.task_tp > 0.0 {
                self.cruise_anchor_throughput = Some(input.task_tp);
            }
            return None;
        };

        if anchor <= 0.0 || input.task_tp >= anchor * 0.65 {
            self.low_water_streak = 0;
            if input.task_tp > anchor {
                self.cruise_anchor_throughput = Some(input.task_tp);
            }
            return None;
        }

        self.low_water_streak = self.low_water_streak.saturating_add(1);
        if self.low_water_streak < 2 {
            return None;
        }
        self.low_water_streak = 0;

        if input.task_tp < anchor * 0.50 && input.desired > input.min_threads {
            let next = (input.desired - 1).max(input.min_threads);
            self.cruise_anchor_throughput = None;
            self.settling_until = Some(input.now + input.config.settling_duration);
            return Some(BbrPccDecision::SetThreads(next));
        }
        if input.desired < input.max_threads {
            return Some(self.start_reprobe_up(
                input.now,
                input.task_tp,
                input.desired,
                input.max_threads,
                false,
                &input.config,
            ));
        }
        None
    }

    fn enter_drain(&mut self, now: Instant, config: &BbrPccConfig) {
        self.phase = BbrPccPhase::Drain;
        self.drain_ready_at = Some(now + config.drain_stable_duration);
        self.low_water_streak = 0;
    }

    fn enter_cruise(&mut self, now: Instant, anchor: Option<f64>, reprobe_after: Duration) {
        self.phase = BbrPccPhase::Cruise;
        self.drain_ready_at = None;
        self.low_water_streak = 0;
        self.cruise_anchor_throughput = anchor.filter(|tp| *tp > 0.0 && tp.is_finite());
        self.next_reprobe_at = Some(now + reprobe_after);
    }

    fn advance_reprobe_interval(&mut self, config: &BbrPccConfig) -> Duration {
        let exp = self.reprobe_backoff_exp.min(3);
        self.reprobe_backoff_exp = (self.reprobe_backoff_exp + 1).min(3);
        config.cruise_reprobe_base * (1u32 << exp)
    }

    fn start_reprobe_down(
        &mut self,
        now: Instant,
        task_tp: f64,
        desired: usize,
        next: usize,
        config: &BbrPccConfig,
    ) -> BbrPccDecision {
        self.baseline_throughput = Some(task_tp);
        self.baseline_threads = desired;
        self.drain_ready_at = None;
        self.phase = BbrPccPhase::Reprobe(ProbeDirection::Down);
        self.settling_until = Some(now + config.settling_duration);
        BbrPccDecision::SetThreads(next)
    }

    fn start_reprobe_up(
        &mut self,
        now: Instant,
        task_tp: f64,
        desired: usize,
        max_threads: usize,
        saturated: bool,
        config: &BbrPccConfig,
    ) -> BbrPccDecision {
        let next = (desired + 1).min(max_threads);
        self.baseline_throughput = Some(task_tp);
        self.baseline_threads = desired;
        self.probe_was_saturated = saturated;
        self.phase = BbrPccPhase::Reprobe(ProbeDirection::Up);
        self.settling_until = Some(now + config.settling_duration);
        BbrPccDecision::SetThreads(next)
    }
}

/// Low-concurrency starting thread count per adaptive profile.
pub fn initial_desired_threads(profile: AdaptiveProfile, cap: usize) -> usize {
    let cap = cap.max(1);
    match profile {
        AdaptiveProfile::Conservative => 1.min(cap),
        AdaptiveProfile::Balanced => 2.min(cap),
        AdaptiveProfile::Aggressive => 4.min(cap),
    }
}

/// Combine the user's downstream bandwidth cap with the active global/scheduled rate limit.
/// Returns `None` when both are `0` (unbounded auto-discovery).
pub fn effective_bandwidth_cap(downstream_bps: u64, active_rate_limit_bps: u64) -> Option<f64> {
    match (downstream_bps, active_rate_limit_bps) {
        (0, 0) => None,
        (d, 0) => Some(d as f64),
        (0, r) => Some(r as f64),
        (d, r) => Some(d.min(r) as f64),
    }
}

/// Compare PCC utility `(U(new), U(base))` after clamping effective throughput to `cap_bps`.
pub fn compare_pcc_utility(
    base_tp: f64,
    base_threads: usize,
    new_tp: f64,
    new_threads: usize,
    cap_bps: Option<f64>,
    cost_per_thread: f64,
) -> (f64, f64) {
    let clamp = |tp: f64| -> f64 {
        let clean = if tp.is_finite() && tp > 0.0 { tp } else { 0.0 };
        match cap_bps {
            Some(cap) if cap > 0.0 => clean.min(cap),
            _ => clean,
        }
    };
    let b = clamp(base_tp);
    let n = clamp(new_tp);
    let ref_bw = b.max(n);
    if ref_bw <= 0.0 {
        return (
            -cost_per_thread * new_threads as f64,
            -cost_per_thread * base_threads as f64,
        );
    }
    let u_new = n / ref_bw - cost_per_thread * new_threads as f64;
    let u_base = b / ref_bw - cost_per_thread * base_threads as f64;
    (u_new, u_base)
}

fn is_saturated(global_tp: f64, cap_bps: Option<f64>, config: &BbrPccConfig) -> bool {
    cap_bps.is_some_and(|cap| cap > 0.0 && global_tp >= cap * config.target_utilization)
}

fn is_below_low_water(global_tp: f64, cap_bps: Option<f64>, config: &BbrPccConfig) -> bool {
    cap_bps.is_some_and(|cap| cap > 0.0 && global_tp < cap * config.low_utilization_ratio)
}

#[cfg(test)]
mod tests;
