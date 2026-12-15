//! Benchmarks for the BBR + PCC concurrency controller.
//!
//! All controller arithmetic is synchronous and lock-free.
//!
//! Run: `cargo bench -p limedl-engine --bench bbr_pcc`

use std::time::{Duration, Instant};

use divan::Bencher;
use limedl_engine::bbr_pcc::{
    AdaptiveProfile, BbrPccConfig, BbrPccPhase, BbrPccState, StepInput, compare_pcc_utility,
    initial_desired_threads,
};
use limedl_types::types::AppSettings;

fn main() {
    divan::main();
}

const PROFILES: [AdaptiveProfile; 3] = [
    AdaptiveProfile::Conservative,
    AdaptiveProfile::Balanced,
    AdaptiveProfile::Aggressive,
];

#[divan::bench(args = PROFILES)]
fn bench_initial_desired(profile: AdaptiveProfile) -> usize {
    initial_desired_threads(divan::black_box(profile), divan::black_box(16))
}

#[divan::bench]
fn bench_compare_pcc_utility() -> (f64, f64) {
    compare_pcc_utility(
        divan::black_box(18_000_000.0),
        divan::black_box(4),
        divan::black_box(24_000_000.0),
        divan::black_box(6),
        divan::black_box(Some(50_000_000.0)),
        divan::black_box(0.03),
    )
}

#[divan::bench]
fn bench_sample_throughput(bencher: Bencher) {
    let t0 = Instant::now();
    bencher
        .with_inputs(|| BbrPccState::initial(None, None))
        .bench_local_values(|mut state| {
            let mut bytes = 0u64;
            for i in 1..=100u64 {
                bytes += 262_144;
                divan::black_box(state.sample_throughput(bytes, t0 + Duration::from_secs(i * 2)));
            }
        });
}

#[divan::bench]
fn bench_step_startup_to_cruise(bencher: Bencher) {
    let settings = AppSettings::default();
    let config = BbrPccConfig::from_settings(&settings, AdaptiveProfile::Balanced);
    let t0 = Instant::now();
    bencher
        .with_inputs(|| BbrPccState::initial(Some(AdaptiveProfile::Balanced), Some(2)))
        .bench_local_values(|mut state| {
            for i in 0..10u64 {
                let phase_tp = match state.phase {
                    BbrPccPhase::Startup => 5_000_000.0,
                    _ => 9_500_000.0,
                };
                divan::black_box(state.step(StepInput {
                    now: t0 + Duration::from_secs(i * 3),
                    task_tp: phase_tp,
                    global_tp: phase_tp,
                    desired: 2,
                    allocated: 2,
                    active_workers: 2,
                    min_threads: 1,
                    max_threads: 8,
                    remaining_chunks: 16,
                    effective_cap_bps: Some(10_000_000.0),
                    config,
                }));
            }
        });
}
