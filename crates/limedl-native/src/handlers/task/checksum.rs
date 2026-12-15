//! Multi-algorithm file checksum modal callbacks (`BLAKE3`, `SHA-256`, `SHA-512`).

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::time::{Duration, Instant};

use parking_lot::Mutex;

use limedl_core::dispatcher::{ChecksumTarget, Dispatcher};
use limedl_types::checksum::{MultiChecksumDigests, calculate_multi_checksum_with_progress};
use limedl_types::error::DownloadError;
use limedl_types::types::TaskId;

use crate::bridge::{TaskStore, format_bytes};
use crate::context::AppContext;
use crate::handlers::common::{read_ui, with_ui};
use crate::i18n;
use crate::toast::{ToastQueue, push_toast};
use crate::{ChecksumState, MainActions, MainWindow};
use slint::ComponentHandle;

/// Coordinates active checksum scans so closing or reopening cancels stale I/O.
#[derive(Default)]
struct ScanController {
    run_id: AtomicU64,
    active_cancel: Mutex<Option<Arc<AtomicBool>>>,
}

impl ScanController {
    fn begin_scan(&self) -> (u64, Arc<AtomicBool>) {
        let id = self.run_id.fetch_add(1, Ordering::AcqRel) + 1;
        let cancel = Arc::new(AtomicBool::new(false));
        let mut guard = self.active_cancel.lock();
        if let Some(prev) = guard.replace(cancel.clone()) {
            prev.store(true, Ordering::Relaxed);
        }
        (id, cancel)
    }

    fn cancel_all(&self) {
        self.run_id.fetch_add(1, Ordering::AcqRel);
        if let Some(prev) = self.active_cancel.lock().take() {
            prev.store(true, Ordering::Relaxed);
        }
    }

    fn is_current(&self, id: u64) -> bool {
        self.run_id.load(Ordering::Acquire) == id
    }
}

/// Compare an expected checksum input against the three computed digests.
pub(crate) fn match_expected_hash(
    input: &str,
    blake3: &str,
    sha256: &str,
    sha512: &str,
) -> (&'static str, &'static str) {
    let needle = input.trim();
    if needle.is_empty() {
        return ("none", "");
    }
    if !blake3.is_empty() && needle.eq_ignore_ascii_case(blake3) {
        return ("match", "BLAKE3");
    }
    if !sha256.is_empty() && needle.eq_ignore_ascii_case(sha256) {
        return ("match", "SHA-256");
    }
    if !sha512.is_empty() && needle.eq_ignore_ascii_case(sha512) {
        return ("match", "SHA-512");
    }
    ("mismatch", "")
}

fn apply_match_state(state: &ChecksumState<'_>) {
    let input = state.get_expected_input();
    let blake3 = state.get_blake3_hash();
    let sha256 = state.get_sha256_hash();
    let sha512 = state.get_sha512_hash();
    let (status, alg) = match_expected_hash(&input, &blake3, &sha256, &sha512);
    state.set_match_status(status.into());
    state.set_matched_algorithm(alg.into());
}

fn format_scan_progress(done: u64, total: u64) -> (f32, String) {
    if total == 0 {
        return (1.0, "100%".to_string());
    }
    let ratio = (done as f64 / total as f64).clamp(0.0, 1.0) as f32;
    let pct = (ratio * 100.0).round() as u32;
    let text = format!("{pct}% ({} / {})", format_bytes(done), format_bytes(total));
    (ratio, text)
}

fn reset_modal_for_scan(ui: &MainWindow, id_str: &str, file_name: &str, preserve_expected: bool) {
    let state = ui.global::<ChecksumState>();
    state.set_show_checksum_dialog(true);
    state.set_task_id(id_str.into());
    state.set_file_name(file_name.into());
    state.set_file_path("".into());
    state.set_file_size_text("".into());
    state.set_file_status("completed".into());
    state.set_status("loading".into());
    state.set_progress(0.0);
    state.set_progress_text("0%".into());
    state.set_error_message("".into());
    state.set_blake3_hash("".into());
    state.set_sha256_hash("".into());
    state.set_sha512_hash("".into());
    if !preserve_expected {
        state.set_expected_input("".into());
    }
    state.set_match_status("none".into());
    state.set_matched_algorithm("".into());
}

fn apply_resolved_target(ui: &MainWindow, target: &ChecksumTarget, preserve_expected: bool) {
    let state = ui.global::<ChecksumState>();
    state.set_file_name(target.file_name.as_str().into());
    state.set_file_path(target.target_path.to_string_lossy().as_ref().into());
    state.set_file_status(target.file_status.into());
    if target.is_directory {
        state.set_file_size_text("".into());
    } else {
        state.set_file_size_text(format_bytes(target.total_bytes).into());
        let (_, progress_text) = format_scan_progress(0, target.total_bytes);
        state.set_progress_text(progress_text.into());
    }
    if !preserve_expected && let Some(expected) = &target.expected_checksum {
        state.set_expected_input(expected.as_str().into());
    }
}

fn apply_digests(ui: &MainWindow, digests: &MultiChecksumDigests) {
    let state = ui.global::<ChecksumState>();
    state.set_status("ready".into());
    state.set_progress(1.0);
    state.set_progress_text(
        format_scan_progress(digests.total_bytes, digests.total_bytes)
            .1
            .into(),
    );
    state.set_blake3_hash(digests.blake3.as_str().into());
    state.set_sha256_hash(digests.sha256.as_str().into());
    state.set_sha512_hash(digests.sha512.as_str().into());
    apply_match_state(&state);
}

fn start_checksum_scan(
    ui_weak: &slint::Weak<MainWindow>,
    store: &Arc<Mutex<TaskStore>>,
    dispatcher: &Arc<Dispatcher>,
    controller: &Arc<ScanController>,
    id_str: String,
    preserve_expected: bool,
) {
    let Ok(task_id) = TaskId::from_wire_string(&id_str) else {
        tracing::warn!("校验文件失败: 无法解析任务 ID {id_str}");
        return;
    };

    let (lang, initial_name) = {
        let guard = store.lock();
        let name = guard
            .get_summary(&id_str)
            .map(|summary| summary.file_name)
            .unwrap_or_else(|| id_str.clone());
        (guard.language(), name)
    };

    with_ui(ui_weak, |ui| {
        reset_modal_for_scan(&ui, &id_str, &initial_name, preserve_expected);
    });

    let (run_id, cancel) = controller.begin_scan();
    let ui_weak = ui_weak.clone();
    let dispatcher = dispatcher.clone();
    let controller = controller.clone();

    tokio::spawn(async move {
        let target = match dispatcher.resolve_checksum_target(&task_id).await {
            Ok(target) => target,
            Err(err) => {
                if controller.is_current(run_id) {
                    let msg = i18n::format_checksum_failed(&format!("{err:#}"), lang);
                    let _ = slint::invoke_from_event_loop(move || {
                        with_ui(&ui_weak, |ui| {
                            let state = ui.global::<ChecksumState>();
                            state.set_status("error".into());
                            state.set_error_message(msg.into());
                        });
                    });
                }
                return;
            }
        };

        if !controller.is_current(run_id) {
            return;
        }

        let target_for_ui = target.clone();
        let _ = slint::invoke_from_event_loop({
            let ui_weak = ui_weak.clone();
            move || {
                with_ui(&ui_weak, |ui| {
                    apply_resolved_target(&ui, &target_for_ui, preserve_expected);
                });
            }
        });

        if target.is_directory {
            let msg = i18n::format_checksum_dir_unsupported(lang).to_string();
            let _ = slint::invoke_from_event_loop(move || {
                with_ui(&ui_weak, |ui| {
                    let state = ui.global::<ChecksumState>();
                    state.set_status("error".into());
                    state.set_error_message(msg.into());
                });
            });
            return;
        }

        let started = Instant::now();
        let last_tick_ms = Arc::new(AtomicU64::new(0));
        let progress_ui = ui_weak.clone();
        let progress_ctl = controller.clone();
        let progress_tick = last_tick_ms.clone();

        let result = calculate_multi_checksum_with_progress(
            target.target_path.clone(),
            cancel,
            move |done, total| {
                if !progress_ctl.is_current(run_id) {
                    return;
                }
                let elapsed_ms = started.elapsed().as_millis() as u64;
                let prev = progress_tick.load(Ordering::Relaxed);
                if done < total && elapsed_ms.saturating_sub(prev) < 80 {
                    return;
                }
                progress_tick.store(elapsed_ms, Ordering::Relaxed);
                let (ratio, text) = format_scan_progress(done, total);
                let ui_weak = progress_ui.clone();
                let ctl = progress_ctl.clone();
                let _ = slint::invoke_from_event_loop(move || {
                    if ctl.is_current(run_id) {
                        with_ui(&ui_weak, |ui| {
                            let state = ui.global::<ChecksumState>();
                            state.set_progress(ratio);
                            state.set_progress_text(text.into());
                        });
                    }
                });
            },
        )
        .await;

        if !controller.is_current(run_id) {
            return;
        }

        match result {
            Ok(digests) => {
                let _ = dispatcher.persist_task_checksum(&task_id, &digests).await;
                let _ = slint::invoke_from_event_loop(move || {
                    if controller.is_current(run_id) {
                        with_ui(&ui_weak, |ui| apply_digests(&ui, &digests));
                    }
                });
            }
            Err(DownloadError::Canceled) => {}
            Err(err) => {
                tracing::error!("校验文件失败: {err:#}");
                let msg = i18n::format_checksum_failed(&format!("{err:#}"), lang);
                let _ = slint::invoke_from_event_loop(move || {
                    if controller.is_current(run_id) {
                        with_ui(&ui_weak, |ui| {
                            let state = ui.global::<ChecksumState>();
                            state.set_status("error".into());
                            state.set_error_message(msg.into());
                        });
                    }
                });
            }
        }
    });
}

/// Wire file-checksum modal callbacks on `MainActions` and `ChecksumState`.
pub fn register(ctx: &AppContext) {
    let ui = ctx.ui_weak.upgrade().expect("MainWindow alive at register");
    let controller = Arc::new(ScanController::default());

    {
        let ui_weak = ctx.ui_weak.clone();
        let store = ctx.store.clone();
        let dispatcher = ctx.dispatcher.clone();
        let controller = controller.clone();
        ui.global::<MainActions>()
            .on_verify_task_integrity(move |id_str| {
                start_checksum_scan(
                    &ui_weak,
                    &store,
                    &dispatcher,
                    &controller,
                    id_str.to_string(),
                    false,
                );
            });
    }

    {
        let ui_weak = ctx.ui_weak.clone();
        let controller = controller.clone();
        ui.global::<ChecksumState>()
            .on_close_checksum_dialog(move || {
                controller.cancel_all();
                with_ui(&ui_weak, |ui| {
                    ui.global::<ChecksumState>().set_show_checksum_dialog(false);
                });
            });
    }

    {
        let ui_weak = ctx.ui_weak.clone();
        let store = ctx.store.clone();
        let dispatcher = ctx.dispatcher.clone();
        let controller = controller.clone();
        ui.global::<ChecksumState>().on_recompute_checksum(move || {
            let Some(id_str) = read_ui(&ui_weak, |ui| {
                ui.global::<ChecksumState>().get_task_id().to_string()
            }) else {
                return;
            };
            if id_str.is_empty() {
                return;
            }
            start_checksum_scan(&ui_weak, &store, &dispatcher, &controller, id_str, true);
        });
    }

    {
        let ui_weak = ctx.ui_weak.clone();
        let store = ctx.store.clone();
        let toast_queue: ToastQueue = ctx.toast_queue.clone();
        ui.global::<ChecksumState>()
            .on_copy_hash(move |alg, value| {
                if value.is_empty() {
                    return;
                }
                if let Ok(mut clipboard) = arboard::Clipboard::new() {
                    let _ = clipboard.set_text(value.as_str());
                }
                let lang = store.lock().language();
                push_toast(
                    &ui_weak,
                    &toast_queue,
                    i18n::format_toast_checksum_copied(alg.as_str(), lang),
                    "success",
                    Duration::from_secs(3),
                );
            });
    }

    {
        let ui_weak = ctx.ui_weak.clone();
        ui.global::<ChecksumState>()
            .on_expected_input_changed(move |_text| {
                with_ui(&ui_weak, |ui| {
                    apply_match_state(&ui.global::<ChecksumState>());
                });
            });
    }
}

#[cfg(test)]
mod tests {
    use super::match_expected_hash;

    #[test]
    fn match_expected_hash_handles_whitespace_and_case() {
        let b3 = "6437b3ac38465133ffb63b75273a8db548c558465d79db03fd359c6cd5bd9d85";
        let s256 = "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad";
        let s512 = "ddaf35a193617abacc417349ae20413112e6fa4e89a97ea20a9eeee64b55d39a2192992a274fc1a836ba3c23a3feebbd454d4423643ce80e2a9ac94fa54ca49f";

        assert_eq!(match_expected_hash("   ", b3, s256, s512), ("none", ""));
        assert_eq!(
            match_expected_hash(&format!("  {}  ", b3.to_uppercase()), b3, s256, s512),
            ("match", "BLAKE3")
        );
        assert_eq!(
            match_expected_hash(&s256.to_uppercase(), b3, s256, s512),
            ("match", "SHA-256")
        );
        assert_eq!(
            match_expected_hash(s512, b3, s256, s512),
            ("match", "SHA-512")
        );
        assert_eq!(
            match_expected_hash("deadbeef", b3, s256, s512),
            ("mismatch", "")
        );
    }
}
