//! Real-world A/B download benchmark comparing `Automatic` (adaptive) vs
//! `Traditional` (fixed) scheduling modes against live HTTP/HTTPS URLs.
//!
//! Example:
//! ```bash
//! cargo run --release -p limedl-core --example ab_download -- \
//!   --url https://example.com/large-file.iso \
//!   --rounds 3
//! ```

use std::sync::Arc;
use std::time::{Duration, Instant};

use anyhow::{Context, Result, bail};
use clap::{Parser, ValueEnum};
use limedl_engine::manager::DownloadManager;
use limedl_http::rate_limiter::RateLimiter;
use limedl_types::event_bus::EventBus;
use limedl_types::types::{
    AdaptiveProfile, AppSettings, AutomaticSchedulerSettings, ChecksumMode, ChunkSizeStrategy,
    DownloadState, SchedulerMode, SchedulerSettings, StartDownloadRequest, ThreadMode,
    TraditionalSchedulerSettings,
};
use tempfile::tempdir;

#[derive(Debug, Clone, Copy, ValueEnum)]
enum ProfileArg {
    Conservative,
    Balanced,
    Aggressive,
}

impl From<ProfileArg> for AdaptiveProfile {
    fn from(value: ProfileArg) -> Self {
        match value {
            ProfileArg::Conservative => Self::Conservative,
            ProfileArg::Balanced => Self::Balanced,
            ProfileArg::Aggressive => Self::Aggressive,
        }
    }
}

#[derive(Debug, Parser)]
#[command(
    name = "ab_download",
    about = "Compare Automatic (adaptive) vs Traditional (fixed) download performance on real URLs"
)]
struct Args {
    /// Target URL(s) to download concurrently in each round.
    #[arg(long = "url", required = true)]
    urls: Vec<String>,

    /// Number of A/B rounds (each round runs both Automatic and Traditional).
    #[arg(long, default_value_t = 3)]
    rounds: usize,

    /// Adaptive profile used in Automatic mode.
    #[arg(long, value_enum, default_value_t = ProfileArg::Balanced)]
    profile: ProfileArg,

    /// Global max parallel threads in Automatic mode.
    #[arg(long, default_value_t = 16)]
    max_parallel_threads: usize,

    /// Max threads per task in Automatic mode.
    #[arg(long, default_value_t = 8)]
    max_threads_per_task: usize,

    /// Min threads per task in Automatic mode.
    #[arg(long, default_value_t = 1)]
    min_threads_per_task: usize,

    /// Downstream bandwidth cap in Mbps (0 = unlimited/auto).
    #[arg(long, default_value_t = 0)]
    downstream_bandwidth_mbps: u64,

    /// Max parallel tasks in Traditional mode.
    #[arg(long, default_value_t = 3)]
    traditional_tasks: usize,

    /// Fixed threads per task in Traditional mode.
    #[arg(long, default_value_t = 8)]
    traditional_threads: usize,

    /// Status sampling interval in milliseconds.
    #[arg(long, default_value_t = 250)]
    sample_ms: u64,

    /// Per-run timeout in seconds.
    #[arg(long, default_value_t = 600)]
    timeout_secs: u64,

    /// Emit machine-readable JSON summary at the end.
    #[arg(long)]
    json: bool,
}

#[derive(Debug, Clone, Copy)]
enum ModeKind {
    Automatic,
    Traditional,
}

impl ModeKind {
    fn label(self) -> &'static str {
        match self {
            Self::Automatic => "automatic",
            Self::Traditional => "traditional",
        }
    }
}

#[derive(Debug, Clone)]
struct RunMetrics {
    mode: ModeKind,
    round: usize,
    elapsed_secs: f64,
    total_bytes: u64,
    mean_bps: f64,
    median_bps: f64,
    p95_bps: f64,
    peak_bps: f64,
    stddev_bps: f64,
    avg_connections: f64,
    peak_connections: usize,
}

fn build_settings(args: &Args, mode: ModeKind) -> AppSettings {
    let scheduler = match mode {
        ModeKind::Automatic => SchedulerSettings {
            mode: SchedulerMode::Automatic,
            automatic: AutomaticSchedulerSettings {
                max_parallel_threads: args.max_parallel_threads,
                max_threads_per_task: args.max_threads_per_task,
                min_threads_per_task: args.min_threads_per_task,
                adaptive_profile: args.profile.into(),
                downstream_bandwidth_bps: args.downstream_bandwidth_mbps.saturating_mul(125_000),
            },
            chunk_size_strategy: ChunkSizeStrategy::Adaptive,
            ..SchedulerSettings::default()
        },
        ModeKind::Traditional => SchedulerSettings {
            mode: SchedulerMode::Traditional,
            traditional: TraditionalSchedulerSettings {
                max_parallel_tasks: args.traditional_tasks,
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

fn build_request(
    url: &str,
    out_dir: &str,
    name: &str,
    args: &Args,
    mode: ModeKind,
) -> StartDownloadRequest {
    let (thread_mode, thread_count) = match mode {
        ModeKind::Automatic => (Some(ThreadMode::Adaptive), None),
        ModeKind::Traditional => (Some(ThreadMode::Fixed), Some(args.traditional_threads)),
    };
    StartDownloadRequest {
        kind: None,
        url: url.to_string(),
        destination_dir: out_dir.to_string(),
        file_name: Some(name.to_string()),
        user_agent: None,
        thread_mode,
        thread_count,
        max_retries: Some(3),
        checksum: Some(ChecksumMode::None),
        expected_checksum: None,
        selected_file_indices: None,
        start_paused: false,
        headers: None,
        mirror_urls: None,
        priority: None,
    }
}

async fn run_single(args: &Args, mode: ModeKind, round: usize) -> Result<RunMetrics> {
    let temp = tempdir().context("create tempdir")?;
    let state_dir = temp.path().join("state");
    let out_dir = temp.path().join("out");
    std::fs::create_dir_all(state_dir.join("logs"))?;
    std::fs::create_dir_all(&out_dir)?;

    let manager = Arc::new(
        DownloadManager::new_with_components(
            state_dir,
            Arc::new(RateLimiter::default()),
            Arc::new(EventBus::new(2048)),
        )
        .context("init DownloadManager")?,
    );
    manager.apply_settings(build_settings(args, mode)).await?;
    manager
        .scheduler
        .clone()
        .start_scheduler_loop(manager.clone());

    let out_str = out_dir.to_string_lossy().to_string();
    let started_at = Instant::now();
    let mut ids = Vec::with_capacity(args.urls.len());
    for (idx, url) in args.urls.iter().enumerate() {
        let req = build_request(
            url,
            &out_str,
            &format!("round-{round}-{idx}.bin"),
            args,
            mode,
        );
        let id = manager.start(req).await?;
        ids.push(id.to_string());
    }

    let sample_interval = Duration::from_millis(args.sample_ms.max(50));
    let timeout = Duration::from_secs(args.timeout_secs);
    let mut last_tick = Instant::now();
    let mut last_bytes: u64 = 0;
    let mut speed_samples: Vec<f64> = Vec::new();
    let mut conn_samples: Vec<usize> = Vec::new();
    let mut total_bytes;

    loop {
        tokio::time::sleep(sample_interval).await;
        let (done, bytes_now, conns_now) = poll_tasks(&manager, &ids).await?;
        total_bytes = bytes_now;
        conn_samples.push(conns_now);

        let now = Instant::now();
        let dt = now.duration_since(last_tick).as_secs_f64();
        if dt > 0.0 {
            let delta = bytes_now.saturating_sub(last_bytes) as f64;
            speed_samples.push(delta / dt);
        }
        last_tick = now;
        last_bytes = bytes_now;

        if done {
            break;
        }
        if started_at.elapsed() >= timeout {
            manager.controls().shutdown_token.cancel();
            bail!(
                "{} round {round} timed out after {}s",
                mode.label(),
                args.timeout_secs
            );
        }
    }

    let elapsed_secs = started_at.elapsed().as_secs_f64();
    manager.controls().shutdown_token.cancel();
    Ok(summarize_run(
        mode,
        round,
        elapsed_secs,
        total_bytes,
        &mut speed_samples,
        &conn_samples,
    ))
}

async fn poll_tasks(manager: &DownloadManager, ids: &[String]) -> Result<(bool, u64, usize)> {
    let mut all_done = true;
    let mut total_bytes = 0u64;
    let mut total_conns = 0usize;

    for id in ids {
        let status = manager.status(id).await?;
        total_bytes = total_bytes.saturating_add(status.downloaded_bytes);
        total_conns = total_conns.saturating_add(status.connection_count);
        match status.state {
            DownloadState::Completed => {}
            DownloadState::Failed => {
                bail!("task {id} failed: {:?}", status.error);
            }
            _ => all_done = false,
        }
    }
    Ok((all_done, total_bytes, total_conns))
}

fn summarize_run(
    mode: ModeKind,
    round: usize,
    elapsed_secs: f64,
    total_bytes: u64,
    speeds: &mut [f64],
    conns: &[usize],
) -> RunMetrics {
    let mean_bps = if elapsed_secs > 0.0 {
        total_bytes as f64 / elapsed_secs
    } else {
        0.0
    };
    speeds.sort_by(|a, b| a.total_cmp(b));
    let median_bps = percentile(speeds, 0.50);
    let p95_bps = percentile(speeds, 0.95);
    let peak_bps = speeds.last().copied().unwrap_or(0.0);
    let stddev_bps = stddev(speeds);
    let avg_connections = if conns.is_empty() {
        0.0
    } else {
        conns.iter().sum::<usize>() as f64 / conns.len() as f64
    };
    let peak_connections = conns.iter().copied().max().unwrap_or(0);

    RunMetrics {
        mode,
        round,
        elapsed_secs,
        total_bytes,
        mean_bps,
        median_bps,
        p95_bps,
        peak_bps,
        stddev_bps,
        avg_connections,
        peak_connections,
    }
}

fn percentile(sorted: &[f64], q: f64) -> f64 {
    if sorted.is_empty() {
        return 0.0;
    }
    let idx = ((sorted.len() - 1) as f64 * q).round() as usize;
    sorted[idx.min(sorted.len() - 1)]
}

fn stddev(values: &[f64]) -> f64 {
    if values.len() < 2 {
        return 0.0;
    }
    let mean = values.iter().sum::<f64>() / values.len() as f64;
    let var = values.iter().map(|v| (v - mean).powi(2)).sum::<f64>() / values.len() as f64;
    var.sqrt()
}

fn fmt_mbps(bps: f64) -> String {
    format!("{:.2} MiB/s", bps / (1024.0 * 1024.0))
}

fn print_aggregate(label: &str, runs: &[&RunMetrics]) -> (f64, f64) {
    let n = runs.len() as f64;
    let avg_secs = runs.iter().map(|r| r.elapsed_secs).sum::<f64>() / n;
    let avg_mean_bps = runs.iter().map(|r| r.mean_bps).sum::<f64>() / n;
    let avg_med_bps = runs.iter().map(|r| r.median_bps).sum::<f64>() / n;
    let avg_stddev = runs.iter().map(|r| r.stddev_bps).sum::<f64>() / n;
    let avg_conns = runs.iter().map(|r| r.avg_connections).sum::<f64>() / n;
    println!(
        "{label:<12} | time: {avg_secs:>6.2}s | mean: {:>12} | p50: {:>12} | stddev: {:>12} | avg_conns: {avg_conns:>4.1}",
        fmt_mbps(avg_mean_bps),
        fmt_mbps(avg_med_bps),
        fmt_mbps(avg_stddev),
    );
    (avg_secs, avg_mean_bps)
}

fn print_json_summary(runs: &[RunMetrics]) {
    let items: Vec<serde_json::Value> = runs
        .iter()
        .map(|r| {
            serde_json::json!({
                "mode": r.mode.label(),
                "round": r.round,
                "elapsedSecs": r.elapsed_secs,
                "totalBytes": r.total_bytes,
                "meanBps": r.mean_bps,
                "medianBps": r.median_bps,
                "p95Bps": r.p95_bps,
                "peakBps": r.peak_bps,
                "stddevBps": r.stddev_bps,
                "avgConnections": r.avg_connections,
                "peakConnections": r.peak_connections,
            })
        })
        .collect();
    println!(
        "{}",
        serde_json::to_string_pretty(&items).unwrap_or_default()
    );
}

#[tokio::main]
async fn main() -> Result<()> {
    let args = Args::parse();
    if args.rounds == 0 {
        bail!("--rounds must be at least 1");
    }

    let mut results = Vec::with_capacity(args.rounds * 2);
    for round in 1..=args.rounds {
        // Alternate starting mode each round to reduce time-of-day / cache bias.
        let order = if round % 2 == 1 {
            [ModeKind::Automatic, ModeKind::Traditional]
        } else {
            [ModeKind::Traditional, ModeKind::Automatic]
        };

        for mode in order {
            let m = run_single(&args, mode, round).await?;
            println!(
                "[round {}/{}] {:<11} | {:>6.2}s | mean {} | p50 {} | p95 {} | peak {} | conns avg {:.1} max {}",
                round,
                args.rounds,
                m.mode.label(),
                m.elapsed_secs,
                fmt_mbps(m.mean_bps),
                fmt_mbps(m.median_bps),
                fmt_mbps(m.p95_bps),
                fmt_mbps(m.peak_bps),
                m.avg_connections,
                m.peak_connections,
            );
            results.push(m);
        }
    }

    println!("\n=== A/B Summary ({} rounds) ===", args.rounds);
    let auto_runs: Vec<&RunMetrics> = results
        .iter()
        .filter(|r| matches!(r.mode, ModeKind::Automatic))
        .collect();
    let trad_runs: Vec<&RunMetrics> = results
        .iter()
        .filter(|r| matches!(r.mode, ModeKind::Traditional))
        .collect();

    let (auto_secs, auto_bps) = print_aggregate("automatic", &auto_runs);
    let (trad_secs, trad_bps) = print_aggregate("traditional", &trad_runs);

    if trad_bps > 0.0 && auto_secs > 0.0 {
        let throughput_diff_pct = ((auto_bps - trad_bps) / trad_bps) * 100.0;
        let time_diff_pct = ((trad_secs - auto_secs) / trad_secs) * 100.0;
        println!(
            "automatic vs traditional: throughput {throughput_diff_pct:+.1}%, wall-time reduction {time_diff_pct:+.1}%"
        );
    }

    if args.json {
        println!();
        print_json_summary(&results);
    }

    Ok(())
}
