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

    #[test]
    fn multi_step_random_trace_preserves_invariants(
        profile_idx in 0usize..3,
        min_t in 1usize..=4,
        span in 0usize..=12,
        cap_opt in proptest::option::of(100_000.0f64..200_000_000.0),
        steps in prop::collection::vec(
            (
                0u64..=45_000,
                prop_oneof![
                    Just(0.0),
                    Just(-100.0),
                    Just(f64::NAN),
                    Just(f64::INFINITY),
                    1.0f64..300_000_000.0,
                ],
                0.5f64..2.0,
                0usize..=2,
                0usize..=2,
                any::<bool>(),
                0usize..=32,
            ),
            20..=60,
        ),
    ) {
        let profiles = [
            AdaptiveProfile::Conservative,
            AdaptiveProfile::Balanced,
            AdaptiveProfile::Aggressive,
        ];
        let profile = profiles[profile_idx];
        let max_t = min_t + span;
        let config = BbrPccConfig::from_settings(&AppSettings::default(), profile);

        let mut state = BbrPccState::initial(Some(profile), None);
        let mut desired = initial_desired_threads(profile, max_t).clamp(min_t, max_t);
        let mut now = Instant::now();

        for (dt_ms, task_tp, global_mult, alloc_lag, active_lag, penalty, remaining_chunks) in steps {
            now += Duration::from_millis(dt_ms);
            if penalty {
                state.recent_penalty = true;
            }
            let allocated = desired.saturating_sub(alloc_lag).max(1).min(max_t);
            let active_workers = allocated.saturating_sub(active_lag);
            let global_tp = if task_tp.is_finite() && task_tp > 0.0 {
                task_tp * global_mult
            } else {
                0.0
            };

            if let BbrPccDecision::SetThreads(next) = state.step(StepInput {
                now,
                task_tp,
                global_tp,
                desired,
                allocated,
                active_workers,
                min_threads: min_t,
                max_threads: max_t,
                remaining_chunks,
                effective_cap_bps: cap_opt,
                config,
            }) {
                prop_assert!(next >= min_t && next <= max_t, "next={next} out of [{min_t}, {max_t}]");
                desired = next;
            }

            prop_assert!(state.reprobe_backoff_exp <= 3);
            prop_assert!(state.peak_throughput.is_finite() && state.peak_throughput >= 0.0);
            prop_assert!(state.btl_bw.is_finite() && state.btl_bw >= 0.0);
            prop_assert!(state.throughput_sum.is_finite() && state.throughput_sum >= 0.0);
        }
    }

    #[test]
    fn closed_loop_converges_on_synthetic_plants(
        shared_bw in 5_000_000.0f64..100_000_000.0,
        per_conn in 1_000_000.0f64..10_000_000.0,
        k_knee in 2usize..=6,
        origin_bw in 2_000_000.0f64..20_000_000.0,
        max_t in 6usize..=16,
    ) {
        let config = BbrPccConfig::from_settings(&AppSettings::default(), AdaptiveProfile::Balanced);
        let run_plant = |cap: Option<f64>, max_threads: usize, ticks: usize, curve: &dyn Fn(usize) -> f64| {
            let mut state = BbrPccState::initial(Some(AdaptiveProfile::Balanced), None);
            let mut desired = initial_desired_threads(AdaptiveProfile::Balanced, max_threads);
            let mut now = Instant::now();
            for _ in 0..ticks {
                let tp = curve(desired);
                if let BbrPccDecision::SetThreads(next) = state.step(StepInput {
                    now,
                    task_tp: tp,
                    global_tp: tp,
                    desired,
                    allocated: desired,
                    active_workers: desired,
                    min_threads: 1,
                    max_threads,
                    remaining_chunks: 64,
                    effective_cap_bps: cap,
                    config,
                }) {
                    desired = next;
                }
                now += Duration::from_secs(2);
            }
            // Allow any transient single-step Reprobe to settle back before asserting.
            for _ in 0..5 {
                if !matches!(state.phase, BbrPccPhase::Reprobe(_)) {
                    break;
                }
                let tp = curve(desired);
                if let BbrPccDecision::SetThreads(next) = state.step(StepInput {
                    now,
                    task_tp: tp,
                    global_tp: tp,
                    desired,
                    allocated: desired,
                    active_workers: desired,
                    min_threads: 1,
                    max_threads,
                    remaining_chunks: 64,
                    effective_cap_bps: cap,
                    config,
                }) {
                    desired = next;
                }
                now += Duration::from_secs(2);
            }
            (desired, state)
        };

        // 1. Shared bottleneck with matching cap -> drains to 1 thread in Cruise.
        let (d_shared, s_shared) = run_plant(Some(shared_bw), max_t, 25, &|_| shared_bw);
        prop_assert_eq!(d_shared, 1);
        prop_assert_eq!(s_shared.phase, BbrPccPhase::Cruise);

        // 2. Per-connection throttled under cap = k * per_conn -> converges to knee k.
        let cap_k = k_knee as f64 * per_conn;
        let (d_knee, s_knee) = run_plant(Some(cap_k), 12, 30, &|n| (n as f64 * per_conn).min(cap_k));
        prop_assert!(
            d_knee >= k_knee - 1 && d_knee <= k_knee + 1,
            "expected knee near {k_knee}, got {d_knee} (phase={:?})",
            s_knee.phase
        );
        prop_assert!((d_knee as f64 * per_conn).min(cap_k) >= 0.85 * cap_k);

        // 3. Origin bottleneck far below cap -> PCC stops scaling and drains to <= 2.
        let (d_origin, _) = run_plant(Some(origin_bw * 5.0), 12, 20, &|_| origin_bw);
        prop_assert!(d_origin <= 2, "expected origin bottleneck threads <= 2, got {d_origin}");
    }

    #[test]
    fn compare_pcc_utility_algebraic_properties(
        base_tp in 1_000.0f64..100_000_000.0,
        new_tp in 1_000.0f64..100_000_000.0,
        cap_val in 1_000.0f64..100_000_000.0,
        scale in 0.01f64..1000.0,
        n1 in 1usize..=16,
        n2 in 1usize..=16,
        cost in 0.005f64..0.25,
    ) {
        // Scale invariance
        let (u_n_a, u_b_a) = compare_pcc_utility(base_tp, n1, new_tp, n2, Some(cap_val), cost);
        let (u_n_b, u_b_b) = compare_pcc_utility(
            base_tp * scale,
            n1,
            new_tp * scale,
            n2,
            Some(cap_val * scale),
            cost,
        );
        prop_assert!(((u_n_a - u_b_a) - (u_n_b - u_b_b)).abs() < 1e-9);

        // Saturated strict preference for fewer threads
        let lo = n1.min(n2);
        let hi = n1.max(n2);
        if lo < hi {
            let (u_hi, u_lo) = compare_pcc_utility(cap_val * 1.2, lo, cap_val * 1.5, hi, Some(cap_val), cost);
            prop_assert!(u_lo > u_hi, "saturated utility must prefer fewer threads: {u_lo} vs {u_hi}");
        }

        // Non-finite inputs never produce NaN
        for bad in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY, -1.0] {
            let (u1, u2) = compare_pcc_utility(bad, n1, new_tp, n2, Some(cap_val), cost);
            prop_assert!(u1.is_finite() && u2.is_finite());
        }
    }
}
