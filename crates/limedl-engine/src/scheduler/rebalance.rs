//! Rebalance algorithms (traditional & automatic) and thread-budget allocation
//! for [`super::Scheduler`].

use std::sync::Arc;

use foldhash::HashMap;

use super::{
    AUTOMATIC_ROTATION_PASSES, AutomaticRebalanceState, MAX_CONNECTIONS_PER_HOST,
    effective_allocation_cap, hostname_from_manifest,
};
use crate::{
    database::Database,
    download::{ManagedDownload, log_background_error},
    manifest::Manifest,
    now_ms,
    persistence::persist_manifest_snapshots_batch,
    types::{AppSettings, DiskType, DownloadState, QueueSortStrategy},
};

/// States where a rebalance pass must not hand out connections.
pub(super) fn is_terminal_state(state: DownloadState) -> bool {
    matches!(
        state,
        DownloadState::Paused
            | DownloadState::Completed
            | DownloadState::Failed
            | DownloadState::Canceled
            | DownloadState::Verifying
    )
}

/// Put a task into the queued state (no allocation).
pub(super) fn set_queued(manifest: &mut Manifest) {
    manifest.allocated_thread_count = Some(0);
    manifest.connection_count = 0;
    manifest.state = DownloadState::Queued;
}

/// Mark a task as actively downloading with `allocation` connections.
pub(super) fn set_downloading(manifest: &mut Manifest, allocation: usize) {
    manifest.allocated_thread_count = Some(allocation);
    manifest.connection_count = allocation;
    manifest.state = DownloadState::Downloading;
}

/// Per-host connection accounting for one rebalance pass.
pub(super) struct HostCapTracker {
    used: HashMap<String, usize>,
    max_per_host: usize,
}

impl HostCapTracker {
    pub(super) fn new(max_per_host: usize) -> Self {
        Self {
            used: HashMap::default(),
            max_per_host,
        }
    }

    /// Cap `want` by the host's remaining connection budget and record the grant.
    pub(super) fn grant(&mut self, manifest: &Manifest, want: usize) -> usize {
        let Some(host) = hostname_from_manifest(manifest) else {
            return want;
        };
        let used = self.used.get(&host).copied().unwrap_or(0);
        let remaining = self.max_per_host.saturating_sub(used);
        let capped = want.min(remaining);
        if capped > 0 {
            self.record(&host, capped);
        }
        capped
    }

    /// Record `count` additional connections for `host`.
    pub(super) fn record(&mut self, host: &str, count: usize) {
        *self.used.entry(host.to_string()).or_insert(0) += count;
    }

    /// Connections already granted to `host`.
    pub(super) fn used_by(&self, host: &str) -> usize {
        self.used.get(host).copied().unwrap_or(0)
    }
}

pub(super) fn effective_max_connections_per_host(settings: &AppSettings) -> usize {
    if settings.scheduler.expert_mode {
        settings.scheduler.expert.max_connections_per_host
    } else {
        MAX_CONNECTIONS_PER_HOST
    }
}

/// Traditional mode: priority/age order, at most `max_parallel_tasks` running,
/// with at most `max_parallel_hdd` tasks concurrently accessing mechanical drives.
pub(super) fn rebalance_traditional(
    entries: &mut [Arc<ManagedDownload>],
    settings: &AppSettings,
    disk_types: &HashMap<String, DiskType>,
    max_parallel_hdd: usize,
) {
    // Pre-snapshot the sort keys so the comparator does not take each
    // per-download lock twice per comparison.
    entries.sort_by_cached_key(|managed| {
        let core = managed.lock_core();
        (
            std::cmp::Reverse(core.manifest.priority as u8),
            core.manifest.created_at_ms,
        )
    });

    let mut running = 0usize;
    let mut running_hdd = 0usize;
    let mut host_caps = HostCapTracker::new(effective_max_connections_per_host(settings));
    for managed in entries {
        let changed = {
            let mut core = managed.lock_core();
            let manifest = &mut core.manifest;
            let prev_allocation = manifest.allocated_thread_count.unwrap_or(0);
            if is_terminal_state(manifest.state) {
                manifest.allocated_thread_count = Some(0);
                manifest.connection_count = 0;
                continue;
            }

            let is_hdd = disk_types
                .get(&manifest.id)
                .copied()
                .unwrap_or(DiskType::Ssd)
                == DiskType::Hdd;
            let hdd_allowed = !is_hdd || running_hdd < max_parallel_hdd;

            if running < settings.scheduler.traditional.max_parallel_tasks && hdd_allowed {
                let allocation = effective_allocation_cap(manifest, settings).max(1);
                let allocation = host_caps.grant(manifest, allocation);

                if allocation > 0 {
                    set_downloading(manifest, allocation);
                    running = running.saturating_add(1);
                    if is_hdd {
                        running_hdd = running_hdd.saturating_add(1);
                    }
                } else {
                    set_queued(manifest);
                }
            } else {
                set_queued(manifest);
            }
            manifest.updated_at_ms = now_ms();
            manifest.allocated_thread_count.unwrap_or(0) != prev_allocation
        };
        if changed {
            managed.allocation_notify.notify_one();
        }
    }
}

/// Automatic mode: order candidates by static task properties, then split
/// `max_parallel_threads` over them, respecting the media quota (`max_parallel_hdd`).
///
/// The ordering is deliberately **monotonic** (priority, total size, creation
/// time) and the allocation is **sticky**: a task that already holds threads
/// keeps them across passes.  A long-waiting task is only rotated in after
/// [`AUTOMATIC_ROTATION_PASSES`] passes, which bounds churn while preventing
/// starvation.  See [`AutomaticRebalanceState`] for why the old
/// remaining-bytes ordering churned.
pub(super) fn rebalance_automatic(
    entries: &[Arc<ManagedDownload>],
    all_downloads: &[Arc<ManagedDownload>],
    settings: &AppSettings,
    state: &mut AutomaticRebalanceState,
    disk_types: &HashMap<String, DiskType>,
    max_parallel_hdd: usize,
) {
    let mut candidates = sort_automatic_candidates(entries, settings);
    order_and_rotate_candidates(&mut candidates, state, disk_types, max_parallel_hdd);

    let (mut allocations, remaining_budget, mut host_caps) = allocate_initial_minimums(
        &candidates,
        settings,
        settings.scheduler.automatic.max_parallel_threads,
        disk_types,
        max_parallel_hdd,
    );
    distribute_remaining_budget(
        &candidates,
        settings,
        &mut allocations,
        remaining_budget,
        &mut host_caps,
    );

    update_waiting_passes(&candidates, &allocations, state);

    for managed in all_downloads {
        let changed = {
            let mut core = managed.lock_core();
            let manifest = &mut core.manifest;
            let prev_allocation = manifest.allocated_thread_count.unwrap_or(0);
            let allocation = allocations.get(&manifest.id).copied().unwrap_or(0);
            if is_terminal_state(manifest.state) {
                manifest.allocated_thread_count = Some(0);
                manifest.connection_count = 0;
            } else if allocation == 0 {
                set_queued(manifest);
            } else {
                manifest.allocated_thread_count = Some(allocation);
                manifest.connection_count = allocation;
                if manifest.state != DownloadState::Retrying {
                    manifest.state = DownloadState::Downloading;
                }
            }
            manifest.updated_at_ms = now_ms();
            manifest.allocated_thread_count.unwrap_or(0) != prev_allocation
        };
        if changed {
            managed.allocation_notify.notify_one();
        }
    }
}

/// Active candidates ordered according to the configured QueueSortStrategy.
///
/// Every key is a **static** task property (priority, total size, creation
/// time).  The previous implementation ordered on *remaining* bytes, which
/// changes on every progress update; that made the ordering—and therefore the
/// active set—unstable (see [`AutomaticRebalanceState`]).
pub(super) fn sort_automatic_candidates(
    entries: &[Arc<ManagedDownload>],
    settings: &AppSettings,
) -> Vec<Arc<ManagedDownload>> {
    let strategy = if settings.scheduler.expert_mode {
        settings.scheduler.expert.queue_sort_strategy
    } else {
        QueueSortStrategy::PriorityFirst
    };

    let mut keyed: Vec<(u8, u64, u64, &Arc<ManagedDownload>)> = entries
        .iter()
        .filter(|managed| !is_terminal_state(managed.lock_core().manifest.state))
        .map(|managed| {
            let (total, priority, created_at_ms) = {
                let core = managed.lock_core();
                (
                    core.manifest.total_bytes.unwrap_or(0),
                    core.manifest.priority as u8,
                    core.manifest.created_at_ms,
                )
            };
            (priority, total, created_at_ms, managed)
        })
        .collect();

    match strategy {
        QueueSortStrategy::PriorityFirst => {
            // Priority descending, then total size descending, then creation order.
            keyed.sort_by(|(pa, ta, ca, _), (pb, tb, cb, _)| {
                pb.cmp(pa).then_with(|| tb.cmp(ta)).then_with(|| ca.cmp(cb))
            });
        }
        QueueSortStrategy::ShortestJobFirst => {
            // Total size ascending (job length), then priority descending, then creation order.
            keyed.sort_by(|(pa, ta, ca, _), (pb, tb, cb, _)| {
                ta.cmp(tb).then_with(|| pb.cmp(pa)).then_with(|| ca.cmp(cb))
            });
        }
        QueueSortStrategy::Fifo => {
            // Strict creation order ascending (FIFO), then priority descending.
            keyed.sort_by(|(pa, _, ca, _), (pb, _, cb, _)| ca.cmp(cb).then_with(|| pb.cmp(pa)));
        }
    }

    keyed
        .into_iter()
        .map(|(_, _, _, managed)| Arc::clone(managed))
        .collect()
}

fn is_hdd_task(managed: &Arc<ManagedDownload>, disk_types: &HashMap<String, DiskType>) -> bool {
    let id = &managed.lock_core().manifest.id;
    disk_types.get(id).copied().unwrap_or(DiskType::Ssd) == DiskType::Hdd
}

fn try_priority_preemption(
    active: &mut Vec<Arc<ManagedDownload>>,
    waiting: &mut Vec<Arc<ManagedDownload>>,
    disk_types: &HashMap<String, DiskType>,
    active_hdd_count: usize,
    max_parallel_hdd: usize,
) {
    if active.is_empty() || waiting.is_empty() {
        return;
    }
    let hdd_full = active_hdd_count >= max_parallel_hdd;
    let Some((wait_pos, victim_pos)) = waiting.iter().enumerate().find_map(|(w_pos, w)| {
        let w_prio = priority_of(w);
        let must_replace_hdd = hdd_full && is_hdd_task(w, disk_types);
        let victim = active
            .iter()
            .enumerate()
            .filter(|(_, a)| w_prio > priority_of(a))
            .filter(|(_, a)| !must_replace_hdd || is_hdd_task(a, disk_types))
            .min_by_key(|(_, a)| priority_of(a))
            .map(|(a_pos, _)| a_pos);
        victim.map(|v_pos| (w_pos, v_pos))
    }) else {
        return;
    };

    let promoted = waiting.remove(wait_pos);
    let demoted = active.remove(victim_pos);
    active.push(promoted);
    waiting.push(demoted);
}

fn try_starvation_rotation(
    active: &mut Vec<Arc<ManagedDownload>>,
    waiting: &mut Vec<Arc<ManagedDownload>>,
    state: &mut AutomaticRebalanceState,
    disk_types: &HashMap<String, DiskType>,
    active_hdd_count: usize,
    max_parallel_hdd: usize,
) {
    if active.is_empty() || waiting.is_empty() {
        // Nothing to rotate: keep the counter from banking a full period while
        // the budget is not contended, which would rotate immediately once it is.
        state.passes_since_rotation = state
            .passes_since_rotation
            .min(AUTOMATIC_ROTATION_PASSES.saturating_sub(1));
        return;
    }

    state.passes_since_rotation = state.passes_since_rotation.saturating_add(1);
    if state.passes_since_rotation < AUTOMATIC_ROTATION_PASSES {
        return;
    }

    let promote_pos = waiting
        .iter()
        .enumerate()
        .max_by_key(|(_, managed)| {
            let id = &managed.lock_core().manifest.id;
            state.waiting_passes.get(id).copied().unwrap_or(0)
        })
        .map(|(pos, _)| pos)
        .expect("waiting is non-empty");

    let must_replace_hdd =
        active_hdd_count >= max_parallel_hdd && is_hdd_task(&waiting[promote_pos], disk_types);
    let demote_pos = if must_replace_hdd {
        active
            .iter()
            .enumerate()
            .filter(|(_, a)| is_hdd_task(a, disk_types))
            .min_by_key(|(_, a)| priority_of(a))
            .map(|(pos, _)| pos)
    } else {
        None
    };

    let promoted = waiting.remove(promote_pos);
    let demoted = match demote_pos {
        Some(d_pos) => active.remove(d_pos),
        None => active.pop().expect("active is non-empty"),
    };

    active.push(promoted);
    waiting.push(demoted);
    state.passes_since_rotation = 0;
}

/// Order candidates for the automatic allocator, keeping the running set
/// sticky and rotating a long-waiting task in only when needed.
///
/// The list is rebuilt from the static key every pass, so the *order* cannot
/// carry stickiness — the manifest's allocation does.  Incumbents (tasks that
/// held threads last pass) are therefore placed ahead of waiting tasks, which
/// keeps the active set stable regardless of how much progress it made.  Two
/// bounded exceptions can move a waiting task forward:
///
/// - **Priority preemption** — a waiting task that strictly outranks the
///   lowest-priority incumbent takes its slot.  Priority is static, so this is
///   event-driven, not a per-tick race.
/// - **Starvation rotation** — after [`AUTOMATIC_ROTATION_PASSES`] passes the
///   longest-waiting task is rotated in, replacing the lowest-ranked active
///   task.  This bounds starvation without reintroducing churn.
pub(super) fn order_and_rotate_candidates(
    candidates: &mut Vec<Arc<ManagedDownload>>,
    state: &mut AutomaticRebalanceState,
    disk_types: &HashMap<String, DiskType>,
    max_parallel_hdd: usize,
) {
    let (mut active, mut waiting): (Vec<_>, Vec<_>) = candidates
        .drain(..)
        .partition(|managed| prior_allocation(managed) > 0);

    let active_hdd_count = active.iter().filter(|m| is_hdd_task(m, disk_types)).count();

    try_priority_preemption(
        &mut active,
        &mut waiting,
        disk_types,
        active_hdd_count,
        max_parallel_hdd,
    );
    try_starvation_rotation(
        &mut active,
        &mut waiting,
        state,
        disk_types,
        active_hdd_count,
        max_parallel_hdd,
    );

    active.append(&mut waiting);
    *candidates = active;
}

/// The allocation the previous pass wrote for a task (0 when it never ran).
pub(super) fn prior_allocation(managed: &Arc<ManagedDownload>) -> usize {
    managed
        .lock_core()
        .manifest
        .allocated_thread_count
        .unwrap_or(0)
}

/// Task priority as an ordered integer (higher wins).
pub(super) fn priority_of(managed: &Arc<ManagedDownload>) -> u8 {
    managed.lock_core().manifest.priority as u8
}

/// Refresh per-task starvation counters from the allocation just computed.
///
/// Only waiting candidates are tracked, and the map is rebuilt each pass so
/// removed or newly active tasks cannot leak stale counters.
pub(super) fn update_waiting_passes(
    candidates: &[Arc<ManagedDownload>],
    allocations: &HashMap<String, usize>,
    state: &mut AutomaticRebalanceState,
) {
    let mut waiting_passes: HashMap<String, u32> = HashMap::default();
    for managed in candidates {
        let id = managed.lock_core().manifest.id.clone();
        if allocations.get(&id).copied().unwrap_or(0) > 0 {
            continue;
        }
        let passes = state.waiting_passes.get(&id).copied().unwrap_or(0);
        waiting_passes.insert(id, passes.saturating_add(1));
    }
    state.waiting_passes = waiting_passes;
}

/// First pass: give every candidate its minimum share, capped per task, host, and media quota.
pub(super) fn allocate_initial_minimums(
    candidates: &[Arc<ManagedDownload>],
    settings: &AppSettings,
    budget: usize,
    disk_types: &HashMap<String, DiskType>,
    max_parallel_hdd: usize,
) -> (HashMap<String, usize>, usize, HostCapTracker) {
    let min_per_task = settings.scheduler.automatic.min_threads_per_task.max(1);
    let mut allocations: HashMap<String, usize> = HashMap::default();
    let mut host_caps = HostCapTracker::new(effective_max_connections_per_host(settings));
    let mut remaining_budget = budget;
    let mut running_hdd = 0usize;

    for managed in candidates {
        let core = managed.lock_core();
        let id = core.manifest.id.clone();
        let is_hdd = disk_types.get(&id).copied().unwrap_or(DiskType::Ssd) == DiskType::Hdd;

        if remaining_budget == 0 || (is_hdd && running_hdd >= max_parallel_hdd) {
            allocations.insert(id, 0);
            continue;
        }

        let cap = effective_allocation_cap(&core.manifest, settings);
        let start = if remaining_budget >= min_per_task {
            min_per_task
        } else {
            remaining_budget
        }
        .min(cap);
        let start = host_caps.grant(&core.manifest, start);
        if start > 0 && is_hdd {
            running_hdd += 1;
        }
        allocations.insert(id, start);
        remaining_budget = remaining_budget.saturating_sub(start);
    }

    (allocations, remaining_budget, host_caps)
}

/// Second pass: hand the remaining budget out one thread at a time, round-robin.
pub(super) fn distribute_remaining_budget(
    candidates: &[Arc<ManagedDownload>],
    settings: &AppSettings,
    allocations: &mut HashMap<String, usize>,
    mut remaining_budget: usize,
    host_caps: &mut HostCapTracker,
) {
    while remaining_budget > 0 {
        let mut granted = false;
        for managed in candidates {
            let core = managed.lock_core();
            let entry = allocations.entry(core.manifest.id.clone()).or_insert(0);
            // Only distribute remaining budget to candidates that already received
            // an initial allocation (> 0). Candidates that were capped at 0 (e.g. because
            // host cap or HDD quota was reached) must remain at 0.
            if *entry == 0 {
                continue;
            }
            let cap = effective_allocation_cap(&core.manifest, settings);

            let host = hostname_from_manifest(&core.manifest);
            let host_at_cap = host
                .as_ref()
                .is_some_and(|h| host_caps.used_by(h) >= host_caps.max_per_host);

            if *entry < cap && !host_at_cap {
                *entry += 1;
                remaining_budget -= 1;
                if let Some(ref h) = host {
                    host_caps.record(h, 1);
                }
                granted = true;
                if remaining_budget == 0 {
                    break;
                }
            }
        }

        if !granted {
            break;
        }
    }
}

/// Fail-soft batch persist of every non-terminal download's rebalanced manifest.
pub(super) async fn persist_rebalanced(db: &Arc<Database>, all_downloads: &[Arc<ManagedDownload>]) {
    let active_list: Vec<_> = all_downloads
        .iter()
        .filter(|managed| {
            let state = managed.lock_core().manifest.state;
            state != DownloadState::Completed
                && state != DownloadState::Failed
                && state != DownloadState::Canceled
        })
        .cloned()
        .collect();

    if !active_list.is_empty()
        && let Err(error) = persist_manifest_snapshots_batch(db, &active_list).await
    {
        log_background_error("persist rebalanced manifest batch", &error);
        tracing::warn!(
            "batch persist failed for {} active download(s): {}",
            active_list.len(),
            error
        );
    }
}
