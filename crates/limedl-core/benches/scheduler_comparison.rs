//! End-to-end scheduler mode comparison benchmarks (`Automatic` vs `Traditional`).
//!
//! Drives the full [`DownloadManager`] pipeline against `limedl-testkit`'s
//! shared-bandwidth, jitter, and per-connection throttled endpoints.
//!
//! Run:
//! `cargo bench -p limedl-core --features test-utils --bench scheduler_comparison`

use std::sync::Arc;
use std::time::Duration;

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

const FILE_SIZE: u64 = 12 * 1024 * 1024; // 12 MiB
const SHARED_BPS: u64 = 8 * 1024 * 1024; // 8 MiB/s shared bottleneck
const PER_CONN_BPS: u64 = 2 * 1024 * 1024; // 2 MiB/s per connection
const LARGE_FILE_SIZE: u64 = 128 * 1024 * 1024; // 128 MiB
const SEVERE_PER_CONN_BPS: u64 = 512 * 1024; // 512 KiB/s per connection

fn main() {
    divan::main();
}

#[derive(Clone, Copy)]
enum ModePreset {
    Automatic,
    AutomaticHighCap,
    AutomaticHighCapTailSprint,
    Traditional,
    TraditionalFixed4,
}

fn build_settings(mode: ModePreset) -> AppSettings {
    let scheduler = match mode {
        ModePreset::Automatic => SchedulerSettings {
            mode: SchedulerMode::Automatic,
            automatic: AutomaticSchedulerSettings {
                max_parallel_threads: 8,
                max_threads_per_task: 8,
                min_threads_per_task: 1,
                adaptive_profile: AdaptiveProfile::Balanced,
            },
            chunk_size_strategy: ChunkSizeStrategy::Adaptive,
            ..SchedulerSettings::default()
        },
        ModePreset::AutomaticHighCap => SchedulerSettings {
            mode: SchedulerMode::Automatic,
            automatic: AutomaticSchedulerSettings {
                max_parallel_threads: 16,
                max_threads_per_task: 16,
                min_threads_per_task: 1,
                adaptive_profile: AdaptiveProfile::Aggressive,
            },
            chunk_size_strategy: ChunkSizeStrategy::Adaptive,
            ..SchedulerSettings::default()
        },
        ModePreset::AutomaticHighCapTailSprint => SchedulerSettings {
            mode: SchedulerMode::Automatic,
            automatic: AutomaticSchedulerSettings {
                max_parallel_threads: 16,
                max_threads_per_task: 16,
                min_threads_per_task: 1,
                adaptive_profile: AdaptiveProfile::Aggressive,
            },
            chunk_size_strategy: ChunkSizeStrategy::Adaptive,
            tail_sprint_enabled: true,
            ..SchedulerSettings::default()
        },
        ModePreset::Traditional | ModePreset::TraditionalFixed4 => SchedulerSettings {
            mode: SchedulerMode::Traditional,
            traditional: TraditionalSchedulerSettings {
                max_parallel_tasks: 2,
            },
            chunk_size_strategy: ChunkSizeStrategy::Fixed,
            ..SchedulerSettings::default()
        },
    };
    AppSettings {
        scheduler,
        ..AppSettings::default()
    }
}

fn build_request(url: &str, out_dir: &str, name: &str, mode: ModePreset) -> StartDownloadRequest {
    let (thread_mode, thread_count) = match mode {
        ModePreset::Automatic
        | ModePreset::AutomaticHighCap
        | ModePreset::AutomaticHighCapTailSprint => (Some(ThreadMode::Adaptive), None),
        ModePreset::Traditional => (Some(ThreadMode::Fixed), Some(8)),
        ModePreset::TraditionalFixed4 => (Some(ThreadMode::Fixed), Some(4)),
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

async fn run_download_batch(urls: &[String], mode: ModePreset) {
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

    let out_str = out_dir.to_string_lossy().to_string();
    let mut ids = Vec::with_capacity(urls.len());
    for (idx, url) in urls.iter().enumerate() {
        let req = build_request(url, &out_str, &format!("file-{idx}.bin"), mode);
        let id = manager.start(req).await.expect("start download");
        ids.push(id.to_string());
    }

    let deadline = tokio::time::Instant::now() + Duration::from_secs(180);
    loop {
        let mut all_done = true;
        for id in &ids {
            let status = manager.status(id).await.expect("status");
            match status.state {
                DownloadState::Completed => {}
                DownloadState::Failed => {
                    panic!("benchmark download {id} failed: {:?}", status.error);
                }
                _ => {
                    all_done = false;
                }
            }
        }
        if all_done {
            break;
        }
        assert!(
            tokio::time::Instant::now() < deadline,
            "benchmark download timed out"
        );
        tokio::time::sleep(Duration::from_millis(50)).await;
    }

    manager.controls().shutdown_token.cancel();
}

#[divan::bench(sample_count = 3, sample_size = 1)]
fn shared_bandwidth_automatic(bencher: Bencher) {
    let harness = BenchHarness::new(FILE_SIZE);
    let urls = vec![harness.server.file_url_range_shared_bandwidth(SHARED_BPS)];
    bencher.bench_local(|| {
        harness
            .rt
            .block_on(run_download_batch(&urls, ModePreset::Automatic));
    });
}

#[divan::bench(sample_count = 3, sample_size = 1)]
fn shared_bandwidth_traditional(bencher: Bencher) {
    let harness = BenchHarness::new(FILE_SIZE);
    let urls = vec![harness.server.file_url_range_shared_bandwidth(SHARED_BPS)];
    bencher.bench_local(|| {
        harness
            .rt
            .block_on(run_download_batch(&urls, ModePreset::Traditional));
    });
}

#[divan::bench(sample_count = 3, sample_size = 1)]
fn jitter_automatic(bencher: Bencher) {
    let harness = BenchHarness::new(FILE_SIZE);
    let urls = vec![harness.server.file_url_range_jitter(SHARED_BPS, 20, 20)];
    bencher.bench_local(|| {
        harness
            .rt
            .block_on(run_download_batch(&urls, ModePreset::Automatic));
    });
}

#[divan::bench(sample_count = 3, sample_size = 1)]
fn jitter_traditional(bencher: Bencher) {
    let harness = BenchHarness::new(FILE_SIZE);
    let urls = vec![harness.server.file_url_range_jitter(SHARED_BPS, 20, 20)];
    bencher.bench_local(|| {
        harness
            .rt
            .block_on(run_download_batch(&urls, ModePreset::Traditional));
    });
}

#[divan::bench(sample_count = 3, sample_size = 1)]
fn multi_task_per_conn_automatic(bencher: Bencher) {
    let harness = BenchHarness::new(FILE_SIZE / 2);
    let url = harness.server.file_url_range_bandwidth(PER_CONN_BPS);
    let urls = vec![url.clone(), url];
    bencher.bench_local(|| {
        harness
            .rt
            .block_on(run_download_batch(&urls, ModePreset::Automatic));
    });
}

#[divan::bench(sample_count = 3, sample_size = 1)]
fn multi_task_per_conn_traditional(bencher: Bencher) {
    let harness = BenchHarness::new(FILE_SIZE / 2);
    let url = harness.server.file_url_range_bandwidth(PER_CONN_BPS);
    let urls = vec![url.clone(), url];
    bencher.bench_local(|| {
        harness
            .rt
            .block_on(run_download_batch(&urls, ModePreset::Traditional));
    });
}

#[divan::bench(sample_count = 1, sample_size = 1)]
fn large_file_severe_per_conn_automatic_16(bencher: Bencher) {
    let harness = BenchHarness::new(LARGE_FILE_SIZE);
    let urls = vec![harness.server.file_url_range_bandwidth(SEVERE_PER_CONN_BPS)];
    bencher.bench_local(|| {
        harness
            .rt
            .block_on(run_download_batch(&urls, ModePreset::AutomaticHighCap));
    });
}

#[divan::bench(sample_count = 1, sample_size = 1)]
fn large_file_severe_per_conn_automatic_16_tail_sprint(bencher: Bencher) {
    let harness = BenchHarness::new(LARGE_FILE_SIZE);
    let urls = vec![harness.server.file_url_range_bandwidth(SEVERE_PER_CONN_BPS)];
    bencher.bench_local(|| {
        harness.rt.block_on(run_download_batch(
            &urls,
            ModePreset::AutomaticHighCapTailSprint,
        ));
    });
}

#[divan::bench(sample_count = 1, sample_size = 1)]
fn large_file_severe_per_conn_traditional_8(bencher: Bencher) {
    let harness = BenchHarness::new(LARGE_FILE_SIZE);
    let urls = vec![harness.server.file_url_range_bandwidth(SEVERE_PER_CONN_BPS)];
    bencher.bench_local(|| {
        harness
            .rt
            .block_on(run_download_batch(&urls, ModePreset::Traditional));
    });
}

#[divan::bench(sample_count = 1, sample_size = 1)]
fn large_file_severe_per_conn_traditional_4(bencher: Bencher) {
    let harness = BenchHarness::new(LARGE_FILE_SIZE);
    let urls = vec![harness.server.file_url_range_bandwidth(SEVERE_PER_CONN_BPS)];
    bencher.bench_local(|| {
        harness
            .rt
            .block_on(run_download_batch(&urls, ModePreset::TraditionalFixed4));
    });
}
