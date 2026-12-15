//! End-to-end scheduler benchmarks (`BBR + PCC` capped/unbounded vs `Traditional`).
//!
//! Drives the full [`DownloadManager`] pipeline against `limedl-testkit`'s
//! shared-bandwidth, jitter, and per-connection throttled endpoints while
//! sampling live active connection counts.
//!
//! Run:
//! `cargo bench -p limedl-core --features test-utils --bench scheduler_comparison`

use std::sync::Arc;
use std::time::{Duration, Instant};

use divan::Bencher;
use limedl_engine::manager::DownloadManager;
use limedl_http::rate_limiter::RateLimiter;
use limedl_testkit::BenchHarness;
use limedl_types::event_bus::EventBus;
use limedl_types::types::{
    AdaptiveProfile, AppSettings, AutomaticSchedulerSettings, ChecksumMode, ChunkSizeStrategy,
    DownloadState, SchedulerMode, SchedulerSettings, StartDownloadRequest, ThreadMode,
    TraditionalSchedulerSettings,
};
use tempfile::tempdir;

const FILE_SIZE: u64 = 24 * 1024 * 1024; // 24 MiB
const ORIGIN_FILE_SIZE: u64 = 16 * 1024 * 1024; // 16 MiB
const SHARED_BPS: u64 = 8 * 1024 * 1024; // 8 MiB/s shared bottleneck
const ORIGIN_BOTTLENECK_BPS: u64 = 4 * 1024 * 1024; // 4 MiB/s origin limit below user cap
const LARGE_CAP_BPS: u64 = 20 * 1024 * 1024; // 20 MiB/s user cap
const PER_CONN_BPS: u64 = 2 * 1024 * 1024; // 2 MiB/s per connection
const LARGE_FILE_SIZE: u64 = 128 * 1024 * 1024; // 128 MiB
const SEVERE_PER_CONN_BPS: u64 = 512 * 1024; // 512 KiB/s per connection

fn main() {
    divan::main();
}

#[derive(Clone, Copy)]
enum ModePreset {
    BbrPccCapped(u64),
    BbrPccUnbounded,
    BbrPccHighCap,
    BbrPccHighCapTailSprint,
    Traditional8,
    Traditional4,
}

impl ModePreset {
    fn label(self) -> &'static str {
        match self {
            Self::BbrPccCapped(_) => "bbr_pcc_capped",
            Self::BbrPccUnbounded => "bbr_pcc_unbounded",
            Self::BbrPccHighCap => "bbr_pcc_high_cap",
            Self::BbrPccHighCapTailSprint => "bbr_pcc_high_cap_tail_sprint",
            Self::Traditional8 => "traditional_8",
            Self::Traditional4 => "traditional_4",
        }
    }
}

fn build_settings(mode: ModePreset) -> AppSettings {
    let mut scheduler = match mode {
        ModePreset::BbrPccCapped(cap_bps) => SchedulerSettings {
            mode: SchedulerMode::Automatic,
            automatic: AutomaticSchedulerSettings {
                max_parallel_threads: 16,
                max_threads_per_task: 8,
                min_threads_per_task: 1,
                adaptive_profile: AdaptiveProfile::Balanced,
                downstream_bandwidth_bps: cap_bps,
            },
            chunk_size_strategy: ChunkSizeStrategy::Adaptive,
            ..SchedulerSettings::default()
        },
        ModePreset::BbrPccUnbounded => SchedulerSettings {
            mode: SchedulerMode::Automatic,
            automatic: AutomaticSchedulerSettings {
                max_parallel_threads: 16,
                max_threads_per_task: 8,
                min_threads_per_task: 1,
                adaptive_profile: AdaptiveProfile::Balanced,
                downstream_bandwidth_bps: 0,
            },
            chunk_size_strategy: ChunkSizeStrategy::Adaptive,
            ..SchedulerSettings::default()
        },
        ModePreset::BbrPccHighCap => SchedulerSettings {
            mode: SchedulerMode::Automatic,
            automatic: AutomaticSchedulerSettings {
                max_parallel_threads: 16,
                max_threads_per_task: 16,
                min_threads_per_task: 1,
                adaptive_profile: AdaptiveProfile::Aggressive,
                downstream_bandwidth_bps: 0,
            },
            chunk_size_strategy: ChunkSizeStrategy::Adaptive,
            ..SchedulerSettings::default()
        },
        ModePreset::BbrPccHighCapTailSprint => SchedulerSettings {
            mode: SchedulerMode::Automatic,
            automatic: AutomaticSchedulerSettings {
                max_parallel_threads: 16,
                max_threads_per_task: 16,
                min_threads_per_task: 1,
                adaptive_profile: AdaptiveProfile::Aggressive,
                downstream_bandwidth_bps: 0,
            },
            chunk_size_strategy: ChunkSizeStrategy::Adaptive,
            tail_sprint_enabled: true,
            ..SchedulerSettings::default()
        },
        ModePreset::Traditional8 | ModePreset::Traditional4 => SchedulerSettings {
            mode: SchedulerMode::Traditional,
            traditional: TraditionalSchedulerSettings {
                max_parallel_tasks: 2,
            },
            chunk_size_strategy: ChunkSizeStrategy::Fixed,
            ..SchedulerSettings::default()
        },
    };
    if matches!(
        mode,
        ModePreset::BbrPccCapped(_)
            | ModePreset::BbrPccUnbounded
            | ModePreset::BbrPccHighCap
            | ModePreset::BbrPccHighCapTailSprint
    ) {
        // Use fast 500ms scheduler tick so short bench transfers converge quickly.
        scheduler.expert_mode = true;
        scheduler.expert.scheduler_tick_ms = 500;
        scheduler.expert.bbr_settling_secs = 1;
        scheduler.expert.bbr_drain_stable_secs = 2;
    }
    AppSettings {
        scheduler,
        ..AppSettings::default()
    }
}

fn build_request(url: &str, out_dir: &str, name: &str, mode: ModePreset) -> StartDownloadRequest {
    let (thread_mode, thread_count) = match mode {
        ModePreset::BbrPccCapped(_)
        | ModePreset::BbrPccUnbounded
        | ModePreset::BbrPccHighCap
        | ModePreset::BbrPccHighCapTailSprint => (Some(ThreadMode::Adaptive), None),
        ModePreset::Traditional8 => (Some(ThreadMode::Fixed), Some(8)),
        ModePreset::Traditional4 => (Some(ThreadMode::Fixed), Some(4)),
    };
    StartDownloadRequest {
        kind: None,
        url: url.to_string(),
        destination_dir: out_dir.to_string(),
        file_name: Some(name.to_string()),
        user_agent: None,
        thread_mode,
        thread_count,
        max_retries: Some(2),
        checksum: Some(ChecksumMode::None),
        expected_checksum: None,
        selected_file_indices: None,
        start_paused: false,
        headers: None,
        mirror_urls: None,
        priority: None,
    }
}

async fn run_download_batch(scenario: &str, urls: &[String], mode: ModePreset) {
    let temp = tempdir().expect("tempdir");
    let state_dir = temp.path().join("state");
    let out_dir = temp.path().join("out");
    std::fs::create_dir_all(state_dir.join("logs")).ok();
    std::fs::create_dir_all(&out_dir).ok();

    let manager = Arc::new(
        DownloadManager::new_with_components(
            state_dir,
            Arc::new(RateLimiter::default()),
            Arc::new(EventBus::new(1024)),
        )
        .expect("DownloadManager::new_with_components"),
    );
    manager
        .apply_settings(build_settings(mode))
        .await
        .expect("apply_settings");
    manager
        .scheduler
        .clone()
        .start_scheduler_loop(manager.clone());

    let started = Instant::now();
    let out_str = out_dir.to_string_lossy().to_string();
    let mut ids = Vec::with_capacity(urls.len());
    for (idx, url) in urls.iter().enumerate() {
        let req = build_request(url, &out_str, &format!("file-{idx}.bin"), mode);
        let id = manager.start(req).await.expect("start download");
        ids.push(id.to_string());
    }

    let deadline = tokio::time::Instant::now() + Duration::from_secs(180);
    let mut thread_samples: Vec<usize> = Vec::new();
    let mut peak_threads = 0usize;
    let mut last_threads = 0usize;
    let total_bytes;
    let mut last_sample = Instant::now() - Duration::from_millis(200);

    loop {
        let mut all_done = true;
        let mut active_conns = 0usize;
        let mut done_bytes = 0u64;
        for id in &ids {
            let status = manager.status(id).await.expect("status");
            done_bytes = done_bytes.saturating_add(status.downloaded_bytes);
            match status.state {
                DownloadState::Completed => {}
                DownloadState::Failed => {
                    panic!("benchmark download {id} failed: {:?}", status.error);
                }
                _ => {
                    all_done = false;
                    active_conns += status
                        .allocated_thread_count
                        .unwrap_or(status.connection_count);
                }
            }
        }
        if !all_done && last_sample.elapsed() >= Duration::from_millis(150) {
            thread_samples.push(active_conns);
            peak_threads = peak_threads.max(active_conns);
            last_threads = active_conns;
            last_sample = Instant::now();
        }
        if all_done {
            total_bytes = done_bytes;
            break;
        }
        assert!(
            tokio::time::Instant::now() < deadline,
            "benchmark download timed out"
        );
        tokio::time::sleep(Duration::from_millis(50)).await;
    }

    let elapsed = started.elapsed().as_secs_f64().max(1e-6);
    let avg_mib_s = (total_bytes as f64 / (1024.0 * 1024.0)) / elapsed;
    let avg_threads = if thread_samples.is_empty() {
        0.0
    } else {
        thread_samples.iter().sum::<usize>() as f64 / thread_samples.len() as f64
    };
    eprintln!(
        "[bench] scenario={scenario} mode={} elapsed={elapsed:.2}s avg_mib_s={avg_mib_s:.2} avg_threads={avg_threads:.2} peak_threads={peak_threads} final_threads={last_threads}",
        mode.label()
    );

    manager.controls().shutdown_token.cancel();
}

#[divan::bench(sample_count = 1, sample_size = 1)]
fn shared_bandwidth_bbr_pcc_capped(bencher: Bencher) {
    let harness = BenchHarness::new(FILE_SIZE);
    let urls = vec![harness.server.file_url_range_shared_bandwidth(SHARED_BPS)];
    bencher.bench_local(|| {
        harness.rt.block_on(run_download_batch(
            "shared_bandwidth",
            &urls,
            ModePreset::BbrPccCapped(SHARED_BPS),
        ));
    });
}

#[divan::bench(sample_count = 1, sample_size = 1)]
fn shared_bandwidth_bbr_pcc_unbounded(bencher: Bencher) {
    let harness = BenchHarness::new(FILE_SIZE);
    let urls = vec![harness.server.file_url_range_shared_bandwidth(SHARED_BPS)];
    bencher.bench_local(|| {
        harness.rt.block_on(run_download_batch(
            "shared_bandwidth",
            &urls,
            ModePreset::BbrPccUnbounded,
        ));
    });
}

#[divan::bench(sample_count = 1, sample_size = 1)]
fn shared_bandwidth_traditional(bencher: Bencher) {
    let harness = BenchHarness::new(FILE_SIZE);
    let urls = vec![harness.server.file_url_range_shared_bandwidth(SHARED_BPS)];
    bencher.bench_local(|| {
        harness.rt.block_on(run_download_batch(
            "shared_bandwidth",
            &urls,
            ModePreset::Traditional8,
        ));
    });
}

#[divan::bench(sample_count = 1, sample_size = 1)]
fn jitter_bbr_pcc_capped(bencher: Bencher) {
    let harness = BenchHarness::new(FILE_SIZE);
    let urls = vec![harness.server.file_url_range_jitter(SHARED_BPS, 20, 20)];
    bencher.bench_local(|| {
        harness.rt.block_on(run_download_batch(
            "jitter",
            &urls,
            ModePreset::BbrPccCapped(SHARED_BPS),
        ));
    });
}

#[divan::bench(sample_count = 1, sample_size = 1)]
fn jitter_bbr_pcc_unbounded(bencher: Bencher) {
    let harness = BenchHarness::new(FILE_SIZE);
    let urls = vec![harness.server.file_url_range_jitter(SHARED_BPS, 20, 20)];
    bencher.bench_local(|| {
        harness.rt.block_on(run_download_batch(
            "jitter",
            &urls,
            ModePreset::BbrPccUnbounded,
        ));
    });
}

#[divan::bench(sample_count = 1, sample_size = 1)]
fn jitter_traditional(bencher: Bencher) {
    let harness = BenchHarness::new(FILE_SIZE);
    let urls = vec![harness.server.file_url_range_jitter(SHARED_BPS, 20, 20)];
    bencher.bench_local(|| {
        harness.rt.block_on(run_download_batch(
            "jitter",
            &urls,
            ModePreset::Traditional8,
        ));
    });
}

#[divan::bench(sample_count = 1, sample_size = 1)]
fn per_conn_throttled_bbr_pcc_capped(bencher: Bencher) {
    let harness = BenchHarness::new(FILE_SIZE);
    let urls = vec![harness.server.file_url_range_bandwidth(PER_CONN_BPS)];
    bencher.bench_local(|| {
        harness.rt.block_on(run_download_batch(
            "per_conn_throttled",
            &urls,
            ModePreset::BbrPccCapped(SHARED_BPS),
        ));
    });
}

#[divan::bench(sample_count = 1, sample_size = 1)]
fn per_conn_throttled_traditional_8(bencher: Bencher) {
    let harness = BenchHarness::new(FILE_SIZE);
    let urls = vec![harness.server.file_url_range_bandwidth(PER_CONN_BPS)];
    bencher.bench_local(|| {
        harness.rt.block_on(run_download_batch(
            "per_conn_throttled",
            &urls,
            ModePreset::Traditional8,
        ));
    });
}

#[divan::bench(sample_count = 1, sample_size = 1)]
fn origin_limited_below_cap_bbr_pcc(bencher: Bencher) {
    let harness = BenchHarness::new(ORIGIN_FILE_SIZE);
    let urls = vec![
        harness
            .server
            .file_url_range_shared_bandwidth(ORIGIN_BOTTLENECK_BPS),
    ];
    bencher.bench_local(|| {
        harness.rt.block_on(run_download_batch(
            "origin_limited_below_cap",
            &urls,
            ModePreset::BbrPccCapped(LARGE_CAP_BPS),
        ));
    });
}

#[divan::bench(sample_count = 1, sample_size = 1)]
fn multi_task_shared_cap_bbr_pcc(bencher: Bencher) {
    let harness = BenchHarness::new(FILE_SIZE / 2);
    let url = harness.server.file_url_range_shared_bandwidth(SHARED_BPS);
    let urls = vec![url.clone(), url];
    bencher.bench_local(|| {
        harness.rt.block_on(run_download_batch(
            "multi_task_shared_cap",
            &urls,
            ModePreset::BbrPccCapped(SHARED_BPS),
        ));
    });
}

#[divan::bench(sample_count = 1, sample_size = 1)]
fn multi_task_per_conn_bbr_pcc(bencher: Bencher) {
    let harness = BenchHarness::new(FILE_SIZE / 2);
    let url = harness.server.file_url_range_bandwidth(PER_CONN_BPS);
    let urls = vec![url.clone(), url];
    bencher.bench_local(|| {
        harness.rt.block_on(run_download_batch(
            "multi_task_per_conn",
            &urls,
            ModePreset::BbrPccUnbounded,
        ));
    });
}

#[divan::bench(sample_count = 1, sample_size = 1)]
fn multi_task_per_conn_traditional(bencher: Bencher) {
    let harness = BenchHarness::new(FILE_SIZE / 2);
    let url = harness.server.file_url_range_bandwidth(PER_CONN_BPS);
    let urls = vec![url.clone(), url];
    bencher.bench_local(|| {
        harness.rt.block_on(run_download_batch(
            "multi_task_per_conn",
            &urls,
            ModePreset::Traditional8,
        ));
    });
}

#[divan::bench(sample_count = 1, sample_size = 1)]
fn large_file_severe_per_conn_bbr_pcc_16(bencher: Bencher) {
    let harness = BenchHarness::new(LARGE_FILE_SIZE);
    let urls = vec![harness.server.file_url_range_bandwidth(SEVERE_PER_CONN_BPS)];
    bencher.bench_local(|| {
        harness.rt.block_on(run_download_batch(
            "large_file_severe_per_conn",
            &urls,
            ModePreset::BbrPccHighCap,
        ));
    });
}

#[divan::bench(sample_count = 1, sample_size = 1)]
fn large_file_severe_per_conn_bbr_pcc_16_tail_sprint(bencher: Bencher) {
    let harness = BenchHarness::new(LARGE_FILE_SIZE);
    let urls = vec![harness.server.file_url_range_bandwidth(SEVERE_PER_CONN_BPS)];
    bencher.bench_local(|| {
        harness.rt.block_on(run_download_batch(
            "large_file_severe_per_conn",
            &urls,
            ModePreset::BbrPccHighCapTailSprint,
        ));
    });
}

#[divan::bench(sample_count = 1, sample_size = 1)]
fn large_file_severe_per_conn_traditional_8(bencher: Bencher) {
    let harness = BenchHarness::new(LARGE_FILE_SIZE);
    let urls = vec![harness.server.file_url_range_bandwidth(SEVERE_PER_CONN_BPS)];
    bencher.bench_local(|| {
        harness.rt.block_on(run_download_batch(
            "large_file_severe_per_conn",
            &urls,
            ModePreset::Traditional8,
        ));
    });
}

#[divan::bench(sample_count = 1, sample_size = 1)]
fn large_file_severe_per_conn_traditional_4(bencher: Bencher) {
    let harness = BenchHarness::new(LARGE_FILE_SIZE);
    let urls = vec![harness.server.file_url_range_bandwidth(SEVERE_PER_CONN_BPS)];
    bencher.bench_local(|| {
        harness.rt.block_on(run_download_batch(
            "large_file_severe_per_conn",
            &urls,
            ModePreset::Traditional4,
        ));
    });
}
