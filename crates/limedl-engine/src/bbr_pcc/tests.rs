use super::*;
use proptest::prelude::*;

fn test_config() -> BbrPccConfig {
    BbrPccConfig::from_settings(&AppSettings::default(), AdaptiveProfile::Balanced)
}

fn make_input(now: Instant, task_tp: f64, desired: usize, cap_bps: Option<f64>) -> StepInput {
    StepInput {
        now,
        task_tp,
        global_tp: task_tp,
        desired,
        allocated: desired,
        active_workers: desired,
        min_threads: 1,
        max_threads: 8,
        remaining_chunks: 16,
        effective_cap_bps: cap_bps,
        config: test_config(),
    }
}

#[test]
fn initial_desired_threads_starts_low_per_profile() {
    assert_eq!(initial_desired_threads(AdaptiveProfile::Conservative, 8), 1);
    assert_eq!(initial_desired_threads(AdaptiveProfile::Balanced, 8), 2);
    assert_eq!(initial_desired_threads(AdaptiveProfile::Aggressive, 8), 4);
    assert_eq!(initial_desired_threads(AdaptiveProfile::Aggressive, 2), 2);
    assert_eq!(initial_desired_threads(AdaptiveProfile::Balanced, 0), 1);
}

#[test]
fn effective_bandwidth_cap_picks_tighter_non_zero_limit() {
    assert_eq!(effective_bandwidth_cap(0, 0), None);
    assert_eq!(effective_bandwidth_cap(10_000_000, 0), Some(10_000_000.0));
    assert_eq!(effective_bandwidth_cap(0, 5_000_000), Some(5_000_000.0));
    assert_eq!(
        effective_bandwidth_cap(10_000_000, 5_000_000),
        Some(5_000_000.0)
    );
}

#[test]
fn compare_pcc_utility_accepts_linear_scaling_and_rejects_saturated_waste() {
    let cap = Some(100_000_000.0);
    // 2 -> 4 threads doubling throughput under large cap: +0.50 gain vs 0.06 cost.
    let (u_new, u_base) = compare_pcc_utility(4_000_000.0, 2, 8_000_000.0, 4, cap, 0.03);
    assert!(u_new > u_base);

    // Saturated at 100 MB/s: 4 -> 5 threads gives 0 clamped gain, -0.03 cost.
    let (u_new, u_base) = compare_pcc_utility(105_000_000.0, 4, 110_000_000.0, 5, cap, 0.03);
    assert!(u_new < u_base);

    // Origin bottleneck (20 -> 20.4 MB/s): ~2% gain < 3% cost -> rejected.
    let (u_new, u_base) = compare_pcc_utility(20_000_000.0, 4, 20_400_000.0, 5, cap, 0.03);
    assert!(u_new < u_base);

    // Unbounded zero throughput compares thread cost only.
    let (u_new, u_base) = compare_pcc_utility(0.0, 2, 0.0, 3, None, 0.03);
    assert!(u_new < u_base);
}

#[test]
fn startup_jumps_proportionally_and_saturates_into_drain() {
    let mut state = BbrPccState::default();
    let t0 = Instant::now();
    let cap = Some(10_000_000.0); // 10 MB/s cap, target 9.0 MB/s

    // At 2 threads getting 4 MB/s (2 MB/s/thread): headroom = 5 MB/s -> est_add = 3, clamped to desired (2) => 4.
    let d1 = state.step(make_input(t0, 4_000_000.0, 2, cap));
    assert_eq!(d1, BbrPccDecision::SetThreads(4));
    assert_eq!(state.phase, BbrPccPhase::Startup);

    // After settling (2s), 4 threads achieve 9.5 MB/s (saturated >= 9.0 MB/s) -> enters Drain!
    let d2 = state.step(make_input(t0 + Duration::from_secs(3), 9_500_000.0, 4, cap));
    assert_eq!(d2, BbrPccDecision::Hold);
    assert_eq!(state.phase, BbrPccPhase::Drain);
}

#[test]
fn startup_rolls_back_on_origin_bottleneck_and_drains() {
    let mut state = BbrPccState::default();
    let t0 = Instant::now();
    let cap = Some(50_000_000.0);

    // Step 1: 2 threads -> 4 threads
    let d1 = state.step(make_input(t0, 10_000_000.0, 2, cap));
    assert_eq!(d1, BbrPccDecision::SetThreads(4));

    // Step 2: 4 threads still only yields 10.1 MB/s (<3% cost per added thread) -> rollback to 2 & Drain
    let d2 = state.step(make_input(
        t0 + Duration::from_secs(3),
        10_100_000.0,
        4,
        cap,
    ));
    assert_eq!(d2, BbrPccDecision::SetThreads(2));
    assert_eq!(state.phase, BbrPccPhase::Drain);
}

#[test]
fn drain_trims_redundant_threads_down_to_one_when_saturated() {
    let mut state = BbrPccState {
        phase: BbrPccPhase::Drain,
        ..Default::default()
    };
    let t0 = Instant::now();
    let cap = Some(10_000_000.0);

    // Arm drain_ready_at
    assert_eq!(
        state.step(make_input(t0, 9_500_000.0, 3, cap)),
        BbrPccDecision::Hold
    );
    // Still before drain_stable_duration (6s)
    assert_eq!(
        state.step(make_input(t0 + Duration::from_secs(3), 9_500_000.0, 3, cap)),
        BbrPccDecision::Hold
    );

    // After 6s -> trims 3 -> 2
    let t1 = t0 + Duration::from_secs(7);
    assert_eq!(
        state.step(make_input(t1, 9_500_000.0, 3, cap)),
        BbrPccDecision::SetThreads(2)
    );
    assert_eq!(state.phase, BbrPccPhase::Reprobe(ProbeDirection::Down));

    // At 2 threads, still saturated -> accepts and re-enters Drain
    let t2 = t1 + Duration::from_secs(3);
    assert_eq!(
        state.step(make_input(t2, 9_400_000.0, 2, cap)),
        BbrPccDecision::Hold
    );
    assert_eq!(state.phase, BbrPccPhase::Drain);

    // Wait drain_stable -> trims 2 -> 1
    let t3 = t2 + Duration::from_secs(7);
    assert_eq!(
        state.step(make_input(t3, 9_400_000.0, 2, cap)),
        BbrPccDecision::SetThreads(1)
    );

    // At 1 thread, still saturated -> settles into Cruise at 1 thread!
    let t4 = t3 + Duration::from_secs(3);
    assert_eq!(
        state.step(make_input(t4, 9_300_000.0, 1, cap)),
        BbrPccDecision::Hold
    );
    assert_eq!(state.phase, BbrPccPhase::Cruise);
}

#[test]
fn drain_restores_exact_knee_when_trim_causes_speed_drop() {
    let mut state = BbrPccState {
        phase: BbrPccPhase::Drain,
        ..Default::default()
    };
    let t0 = Instant::now();
    state.drain_ready_at = Some(t0);
    let cap = Some(10_000_000.0);

    // 4 threads @ 9.6 MB/s -> probe down to 3 threads
    assert_eq!(
        state.step(make_input(t0 + Duration::from_secs(1), 9_600_000.0, 4, cap)),
        BbrPccDecision::SetThreads(3)
    );

    // 3 threads only gets 7.2 MB/s (per-conn limit 2.4 MB/s) -> rejects and restores 4 in Cruise!
    let d = state.step(make_input(t0 + Duration::from_secs(4), 7_200_000.0, 3, cap));
    assert_eq!(d, BbrPccDecision::SetThreads(4));
    assert_eq!(state.phase, BbrPccPhase::Cruise);
    assert_eq!(state.reprobe_backoff_exp, 1);
}

#[test]
fn cruise_holds_saturated_then_wakes_on_low_water_drop() {
    let mut state = BbrPccState::default();
    let t0 = Instant::now();
    let cap = Some(10_000_000.0);
    state.phase = BbrPccPhase::Cruise;
    state.next_reprobe_at = Some(t0 + Duration::from_secs(30));

    // Saturated at 1 thread: no upward probes
    assert_eq!(
        state.step(make_input(t0 + Duration::from_secs(5), 9_500_000.0, 1, cap)),
        BbrPccDecision::Hold
    );
    assert_eq!(state.phase, BbrPccPhase::Cruise);

    // Two consecutive samples below low water (< 8.2 MB/s) trigger Startup
    assert_eq!(
        state.step(make_input(t0 + Duration::from_secs(7), 6_000_000.0, 1, cap)),
        BbrPccDecision::Hold
    );
    assert_eq!(state.low_water_streak, 1);

    assert_eq!(
        state.step(make_input(t0 + Duration::from_secs(9), 6_000_000.0, 1, cap)),
        BbrPccDecision::Hold
    );
    assert_eq!(state.phase, BbrPccPhase::Startup);
}

#[test]
fn penalty_reduces_threads_and_enters_cruise() {
    let mut state = BbrPccState {
        recent_penalty: true,
        ..Default::default()
    };
    let t0 = Instant::now();

    let d = state.step(make_input(t0, 5_000_000.0, 6, None));
    assert_eq!(d, BbrPccDecision::SetThreads(4));
    assert!(!state.recent_penalty);
    assert_eq!(state.phase, BbrPccPhase::Cruise);
}

#[test]
fn tail_guard_holds_when_remaining_chunks_less_than_desired() {
    let mut state = BbrPccState {
        recent_penalty: false,
        ..Default::default()
    };
    let mut input = make_input(Instant::now(), 5_000_000.0, 4, Some(50_000_000.0));
    input.remaining_chunks = 2;
    assert_eq!(state.step(input), BbrPccDecision::Hold);
    assert_eq!(state.phase, BbrPccPhase::Startup);
}

proptest! {
    #[test]
    fn step_always_respects_thread_bounds(
        desired in 1usize..=32,
        min_t in 1usize..=8,
        span in 0usize..=24,
        task_tp in 0.0f64..200_000_000.0,
        cap_opt in proptest::option::of(1_000_000.0f64..100_000_000.0),
        penalty in any::<bool>(),
    ) {
        let max_t = min_t + span;
        let mut state = BbrPccState {
            recent_penalty: penalty,
            ..Default::default()
        };
        let input = StepInput {
            now: Instant::now(),
            task_tp,
            global_tp: task_tp,
            desired: desired.clamp(min_t, max_t),
            allocated: desired.clamp(min_t, max_t),
            active_workers: desired.clamp(min_t, max_t),
            min_threads: min_t,
            max_threads: max_t,
            remaining_chunks: 64,
            effective_cap_bps: cap_opt,
            config: test_config(),
        };
        if let BbrPccDecision::SetThreads(next) = state.step(input) {
            prop_assert!(next >= min_t && next <= max_t, "next={next} not in [{min_t}, {max_t}]");
        }
    }

    #[test]
    fn effective_cap_is_commutative_and_bounded(a in any::<u64>(), b in any::<u64>()) {
        prop_assert_eq!(effective_bandwidth_cap(a, b), effective_bandwidth_cap(b, a));
        if let Some(cap) = effective_bandwidth_cap(a, b) {
            if a > 0 {
                prop_assert!(cap <= a as f64);
            }
            if b > 0 {
                prop_assert!(cap <= b as f64);
            }
        }
    }
}
