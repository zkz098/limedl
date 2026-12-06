//! Single-writer persistence actor for `core_db` (`downloads.redb`).
//!
//! All mutating operations on `ACTIVE_DOWNLOADS`, `TERMINAL_DOWNLOADS`, and
//! `CHUNK_PROGRESS` are serialized onto one dedicated OS writer thread via a
//! bounded MPSC channel. On each wakeup the actor drains all queued commands,
//! coalesces multiple progress snapshots targeting the same `download_id`, and
//! commits them in a single `redb` write transaction. Periodic durable
//! checkpoints (`Durability::Immediate`) bound progress loss on abrupt crash.

use std::collections::{BTreeMap, HashMap};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, mpsc};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use anyhow::{Context, Result};
use parking_lot::Mutex;
use redb::Durability;
use tokio::sync::oneshot;

use super::chunk_repo::{ProgressBatchEntry, apply_progress_entry};
#[cfg(test)]
use super::manifest_repo::apply_update_download;
use super::manifest_repo::{apply_delete_download, apply_insert_download, apply_set_priority};
use super::schema::{ACTIVE_DOWNLOADS, CHUNK_PROGRESS};
use crate::manifest::{ChunkManifest, Manifest};

pub(crate) enum ReplyChannel {
    Sync(mpsc::SyncSender<Result<()>>),
    Async(oneshot::Sender<Result<()>>),
}

impl ReplyChannel {
    pub(crate) fn send(self, res: Result<()>) {
        match self {
            Self::Sync(tx) => {
                let _ = tx.send(res);
            }
            Self::Async(tx) => {
                let _ = tx.send(res);
            }
        }
    }
}

pub(crate) fn sync_reply() -> (ReplyChannel, mpsc::Receiver<Result<()>>) {
    let (tx, rx) = mpsc::sync_channel(1);
    (ReplyChannel::Sync(tx), rx)
}

pub(crate) fn async_reply() -> (ReplyChannel, oneshot::Receiver<Result<()>>) {
    let (tx, rx) = oneshot::channel();
    (ReplyChannel::Async(tx), rx)
}

pub(crate) enum WriteCommand {
    InsertDownload {
        manifest: Box<Manifest>,
        reply: ReplyChannel,
    },
    #[cfg(test)]
    UpdateDownload {
        manifest: Box<Manifest>,
        reply: ReplyChannel,
    },
    DeleteDownload {
        id: String,
        reply: ReplyChannel,
    },
    SetPriority {
        id: String,
        priority: u8,
        reply: ReplyChannel,
    },
    Progress {
        entry: ProgressBatchEntry,
        reply: Option<ReplyChannel>,
    },
    ProgressBatch {
        entries: Vec<ProgressBatchEntry>,
        reply: Option<ReplyChannel>,
    },
    Shutdown {
        reply: ReplyChannel,
    },
}

/// Bounded capacity for the database writer command queue.
const WRITE_QUEUE_CAPACITY: usize = 4096;
/// Maximum interval between durable (`Durability::Immediate`) checkpoints
/// when non-durable (`Durability::None`) progress commits have occurred.
const CHECKPOINT_INTERVAL: Duration = Duration::from_secs(5);
/// Maximum number of non-durable progress commits before forcing a durable checkpoint.
const CHECKPOINT_COMMIT_THRESHOLD: usize = 50;

pub(crate) struct WriteActorHandle {
    tx: mpsc::SyncSender<WriteCommand>,
    thread: Mutex<Option<JoinHandle<()>>>,
    alive: Arc<AtomicBool>,
}

struct AliveGuard(Arc<AtomicBool>);

impl Drop for AliveGuard {
    fn drop(&mut self) {
        self.0.store(false, Ordering::Release);
    }
}

impl WriteActorHandle {
    pub(crate) fn spawn(core_db: Arc<redb::Database>) -> Result<Self> {
        let (tx, rx) = mpsc::sync_channel::<WriteCommand>(WRITE_QUEUE_CAPACITY);
        let alive = Arc::new(AtomicBool::new(true));
        let thread_alive = Arc::clone(&alive);
        let thread = std::thread::Builder::new()
            .name("limedl-db-writer".to_string())
            .spawn(move || {
                let _guard = AliveGuard(thread_alive);
                run_writer_loop(&core_db, rx);
            })
            .context("failed to spawn database writer thread")?;
        Ok(Self {
            tx,
            thread: Mutex::new(Some(thread)),
            alive,
        })
    }

    pub(crate) fn is_alive(&self) -> bool {
        self.alive.load(Ordering::Acquire)
    }

    pub(crate) fn send(&self, cmd: WriteCommand) -> Result<()> {
        match &cmd {
            WriteCommand::Progress { .. } | WriteCommand::ProgressBatch { .. } => {
                match self.tx.try_send(cmd) {
                    Ok(()) => Ok(()),
                    Err(mpsc::TrySendError::Full(_)) => {
                        anyhow::bail!(
                            "database write queue is full ({WRITE_QUEUE_CAPACITY} pending)"
                        )
                    }
                    Err(mpsc::TrySendError::Disconnected(_)) => {
                        anyhow::bail!("database writer actor has stopped")
                    }
                }
            }
            _ => self
                .tx
                .send(cmd)
                .map_err(|_| anyhow::anyhow!("database writer actor has stopped")),
        }
    }

    pub(crate) fn shutdown(&self) -> Result<()> {
        let mut guard = self.thread.lock();
        let Some(handle) = guard.take() else {
            return Ok(());
        };
        let (reply_tx, reply_rx) = sync_reply();
        if self
            .tx
            .send(WriteCommand::Shutdown { reply: reply_tx })
            .is_ok()
        {
            let _ = reply_rx.recv();
        }
        drop(guard);
        let _ = handle.join();
        Ok(())
    }
}

impl Drop for WriteActorHandle {
    fn drop(&mut self) {
        let _ = self.shutdown();
    }
}

fn merge_progress_entry(existing: &mut ProgressBatchEntry, incoming: ProgressBatchEntry) {
    existing.downloaded_bytes = incoming.downloaded_bytes;
    existing.state = incoming.state;
    existing.updated_at_ms = incoming.updated_at_ms;
    if !incoming.dirty_chunks.is_empty() {
        let mut by_idx: BTreeMap<usize, ChunkManifest> = existing
            .dirty_chunks
            .drain(..)
            .map(|c| (c.index, c))
            .collect();
        for chunk in incoming.dirty_chunks {
            by_idx.insert(chunk.index, chunk);
        }
        existing.dirty_chunks = by_idx.into_values().collect();
    }
}

fn coalesce_progress(pending: &mut HashMap<String, ProgressBatchEntry>, entry: ProgressBatchEntry) {
    match pending.get_mut(&entry.id) {
        Some(existing) => merge_progress_entry(existing, entry),
        None => {
            pending.insert(entry.id.clone(), entry);
        }
    }
}

fn flush_coalesced_progress(
    core_db: &redb::Database,
    pending: &mut HashMap<String, ProgressBatchEntry>,
    replies: &mut Vec<ReplyChannel>,
) {
    if pending.is_empty() {
        for reply in replies.drain(..) {
            reply.send(Ok(()));
        }
        return;
    }

    let result = (|| -> Result<()> {
        let mut tx = core_db
            .begin_write()
            .context("failed to begin progress write transaction")?;
        tx.set_durability(Durability::None)?;
        {
            let mut active = tx.open_table(ACTIVE_DOWNLOADS)?;
            let mut chunks = tx.open_table(CHUNK_PROGRESS)?;
            for entry in pending.values() {
                apply_progress_entry(
                    &mut active,
                    &mut chunks,
                    &entry.id,
                    entry.downloaded_bytes,
                    &entry.dirty_chunks,
                    entry.state,
                    entry.updated_at_ms,
                )?;
            }
        }
        tx.commit()
            .context("failed to commit coalesced progress transaction")?;
        Ok(())
    })();

    pending.clear();
    if let Err(ref err) = result {
        tracing::error!("database writer progress flush failed: {err:#}");
    }

    let mut iter = replies.drain(..);
    if let Some(first) = iter.next() {
        match result {
            Ok(()) => {
                first.send(Ok(()));
                for reply in iter {
                    reply.send(Ok(()));
                }
            }
            Err(err) => {
                let msg = format!("{err:#}");
                first.send(Err(err));
                for reply in iter {
                    reply.send(Err(anyhow::anyhow!("{msg}")));
                }
            }
        }
    }
}

fn flush_durable_barrier(core_db: &redb::Database) -> Result<()> {
    let mut tx = core_db
        .begin_write()
        .context("failed to begin shutdown flush transaction")?;
    tx.set_durability(Durability::Immediate)?;
    tx.commit()
        .context("failed to flush database on shutdown")?;
    Ok(())
}

struct WriterState<'a> {
    core_db: &'a redb::Database,
    pending_progress: HashMap<String, ProgressBatchEntry>,
    progress_replies: Vec<ReplyChannel>,
    last_durable_commit: Instant,
    unflushed_progress_commits: usize,
    saw_durable_lifecycle_commit: bool,
}

impl<'a> WriterState<'a> {
    fn new(core_db: &'a redb::Database) -> Self {
        Self {
            core_db,
            pending_progress: HashMap::new(),
            progress_replies: Vec::new(),
            last_durable_commit: Instant::now(),
            unflushed_progress_commits: 0,
            saw_durable_lifecycle_commit: false,
        }
    }

    fn flush_pending(&mut self) {
        if !self.pending_progress.is_empty() {
            flush_coalesced_progress(
                self.core_db,
                &mut self.pending_progress,
                &mut self.progress_replies,
            );
            self.unflushed_progress_commits += 1;
        } else {
            for r in self.progress_replies.drain(..) {
                r.send(Ok(()));
            }
        }
    }

    fn run_durable_barrier(&mut self) {
        if let Err(err) = flush_durable_barrier(self.core_db) {
            tracing::error!("periodic database checkpoint failed: {err:#}");
        } else {
            self.unflushed_progress_commits = 0;
            self.last_durable_commit = Instant::now();
        }
    }

    fn maybe_checkpoint(&mut self) {
        if self.saw_durable_lifecycle_commit {
            self.unflushed_progress_commits = 0;
            self.last_durable_commit = Instant::now();
            self.saw_durable_lifecycle_commit = false;
            return;
        }
        let threshold_hit = self.unflushed_progress_commits >= CHECKPOINT_COMMIT_THRESHOLD;
        let interval_hit = self.unflushed_progress_commits > 0
            && self.last_durable_commit.elapsed() >= CHECKPOINT_INTERVAL;
        if threshold_hit || interval_hit {
            self.run_durable_barrier();
        }
    }

    /// Returns `true` when the writer loop should exit (`Shutdown`).
    fn handle_command(&mut self, cmd: WriteCommand) -> bool {
        match cmd {
            WriteCommand::Progress { entry, reply } => {
                coalesce_progress(&mut self.pending_progress, entry);
                if let Some(r) = reply {
                    self.progress_replies.push(r);
                }
            }
            WriteCommand::ProgressBatch { entries, reply } => {
                for entry in entries {
                    coalesce_progress(&mut self.pending_progress, entry);
                }
                if let Some(r) = reply {
                    self.progress_replies.push(r);
                }
            }
            WriteCommand::InsertDownload { manifest, reply } => {
                self.pending_progress.remove(&manifest.id);
                self.flush_pending();
                let res = apply_insert_download(self.core_db, &manifest);
                self.saw_durable_lifecycle_commit |= res.is_ok();
                reply.send(res);
            }
            #[cfg(test)]
            WriteCommand::UpdateDownload { manifest, reply } => {
                self.pending_progress.remove(&manifest.id);
                self.flush_pending();
                let res = apply_update_download(self.core_db, &manifest);
                self.saw_durable_lifecycle_commit |= res.is_ok();
                reply.send(res);
            }
            WriteCommand::DeleteDownload { id, reply } => {
                self.pending_progress.remove(&id);
                self.flush_pending();
                let res = apply_delete_download(self.core_db, &id);
                self.saw_durable_lifecycle_commit |= res.is_ok();
                reply.send(res);
            }
            WriteCommand::SetPriority {
                id,
                priority,
                reply,
            } => {
                self.flush_pending();
                let res = apply_set_priority(self.core_db, &id, priority);
                self.saw_durable_lifecycle_commit |= res.is_ok();
                reply.send(res);
            }
            WriteCommand::Shutdown { reply } => {
                self.flush_pending();
                let res = flush_durable_barrier(self.core_db);
                reply.send(res);
                return true;
            }
        }
        false
    }
}

fn run_writer_loop(core_db: &redb::Database, rx: mpsc::Receiver<WriteCommand>) {
    let mut state = WriterState::new(core_db);

    loop {
        let first = match rx.recv_timeout(CHECKPOINT_INTERVAL) {
            Ok(cmd) => cmd,
            Err(mpsc::RecvTimeoutError::Timeout) => {
                if state.unflushed_progress_commits > 0 {
                    state.run_durable_barrier();
                }
                continue;
            }
            Err(mpsc::RecvTimeoutError::Disconnected) => break,
        };

        if state.handle_command(first) {
            return;
        }
        while let Ok(cmd) = rx.try_recv() {
            if state.handle_command(cmd) {
                return;
            }
        }
        state.flush_pending();
        state.maybe_checkpoint();
    }

    state.flush_pending();
    let _ = flush_durable_barrier(core_db);
}
