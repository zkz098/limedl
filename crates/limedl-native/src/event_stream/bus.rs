//! `DownloadEvent` subscriber: one function per event variant, plus the shared
//! "apply to the store and repaint" plumbing.

use std::sync::Arc;
use std::time::Duration;

use notify_rust::Notification;
use parking_lot::Mutex;
use slint::{ComponentHandle, SharedString};

use limedl_core::dispatcher::Dispatcher;
use limedl_types::event_bus::{DownloadEvent, EventReceiver};
use limedl_types::types::{DownloadProgress, DownloadState, DownloadSummary, TaskId};

use crate::bridge::{TaskStore, summary_to_inspector_info};
use crate::context::AppContext;
use crate::handlers::common::with_ui;
use crate::i18n::{self, Language};
use crate::platform_win;
use crate::toast::{ToastQueue, WarningDedup, push_toast};
use crate::ui_sync::{refresh_task_progress, refresh_ui};
use crate::{LabsState, MainWindow, POWER_GUARD};

/// Handles shared by every event arm.
#[derive(Clone)]
struct BusCtx {
    ui_weak: slint::Weak<MainWindow>,
    store: Arc<Mutex<TaskStore>>,
    active_inspector_id: Arc<Mutex<Option<String>>>,
    toast_queue: ToastQueue,
    dispatcher: Arc<Dispatcher>,
}

impl BusCtx {
    fn lang(&self) -> Language {
        self.store.lock().language()
    }
}

/// Apply a store mutation on the UI thread and repaint.
///
/// The store is always updated, but the repaint is skipped while the window is
/// hidden (tray-only operation). `refresh_inspector_for` re-renders the
/// inspector when the changed task is the one it is showing.
fn push_store_update<F>(ctx: &BusCtx, mutate: F, refresh_inspector_for: Option<String>)
where
    F: FnOnce(&mut TaskStore) + Send + 'static,
{
    let ui_weak = ctx.ui_weak.clone();
    let store = ctx.store.clone();
    let active_inspector_id = ctx.active_inspector_id.clone();
    let _ = slint::invoke_from_event_loop(move || {
        with_ui(&ui_weak, |ui| {
            let mut store = store.lock();
            mutate(&mut store);
            let (_, downloading, _, _, _) = store.counts();
            POWER_GUARD.update(downloading);
            if !platform_win::is_window_visible() {
                return;
            }
            let lang = store.language();
            refresh_ui(&ui, &store);

            if let Some(id) = refresh_inspector_for
                && let Some(ref current_id) = *active_inspector_id.lock()
                && current_id == &id
                && let Some(summary) = store.get_summary(current_id)
            {
                ui.set_inspector_info(summary_to_inspector_info(&summary, lang));
            }
        });
    });
}

/// OS notification + toast when a task reaches a terminal state.
fn notify_state_change(
    ctx: &BusCtx,
    summary: &DownloadSummary,
    notifications_enabled: bool,
    lang: Language,
) {
    let (kind, secs) = if matches!(summary.state, DownloadState::Completed) {
        ("success", 5)
    } else if matches!(summary.state, DownloadState::Failed) {
        ("error", 6)
    } else {
        return;
    };

    if notifications_enabled {
        let (title, body) = if matches!(summary.state, DownloadState::Completed) {
            i18n::format_notification_completed(&summary.file_name, lang)
        } else {
            i18n::format_notification_failed(&summary.file_name, summary.error.as_deref(), lang)
        };
        let mut notification = Notification::new();
        notification.appname("limedl").summary(&title).body(&body);
        #[cfg(windows)]
        {
            notification.app_id("limedl");
        }
        let _ = notification.show();
    }

    push_toast(
        &ctx.ui_weak,
        &ctx.toast_queue,
        i18n::format_toast_state(&summary.file_name, &summary.state, lang),
        kind,
        Duration::from_secs(secs),
    );
}

/// A task was added, changed state or removed.
///
/// The engine keeps `Updated` as the only "the row changed" event, so removal is
/// detected by asking the backend about the task: a snapshot for a task it no
/// longer knows about means the row is stale.
async fn on_updated(ctx: &BusCtx, summary: DownloadSummary) {
    let id = summary.id.clone();
    if let Ok(task_id) = TaskId::from_wire_string(&id)
        && ctx.dispatcher.status(&task_id).await.is_err()
    {
        let ui_weak = ctx.ui_weak.clone();
        let store = ctx.store.clone();
        let active_inspector_id = ctx.active_inspector_id.clone();
        let _ = slint::invoke_from_event_loop(move || {
            with_ui(&ui_weak, |ui| {
                let mut store = store.lock();
                store.remove(&id);
                refresh_ui(&ui, &store);

                if let Some(ref current_id) = *active_inspector_id.lock()
                    && current_id == &id
                {
                    ui.set_show_inspector(false);
                }
            });
        });
        return;
    }

    let lang = ctx.lang();
    let notifications_enabled = ctx
        .dispatcher
        .get_settings_blocking()
        .map(|settings| settings.notifications.enabled)
        .unwrap_or(true);
    notify_state_change(ctx, &summary, notifications_enabled, lang);

    let inspector_id = summary.id.clone();
    push_store_update(
        ctx,
        move |store| store.insert_or_update(summary),
        Some(inspector_id),
    );
}

/// High-frequency progress tick.
fn on_progress(ctx: &BusCtx, progress: DownloadProgress) {
    let ui_weak = ctx.ui_weak.clone();
    let store = ctx.store.clone();
    let active_inspector_id = ctx.active_inspector_id.clone();
    let id = progress.id.clone();
    let _ = slint::invoke_from_event_loop(move || {
        with_ui(&ui_weak, |ui| {
            let mut store = store.lock();
            store.update_progress(&progress);
            let (_, downloading, _, _, _) = store.counts();
            POWER_GUARD.update(downloading);
            if !platform_win::is_window_visible() {
                return;
            }
            let lang = store.language();
            refresh_task_progress(&ui, &store, &id);

            if let Some(ref current_id) = *active_inspector_id.lock()
                && current_id == &id
                && let Some(summary) = store.get_summary(current_id)
            {
                ui.set_inspector_info(summary_to_inspector_info(&summary, lang));
            }
        });
    });
}

/// Replace the whole list from the engine after the subscriber lagged: the
/// broadcast channel dropped an unknown number of events, so partial replay is
/// impossible and a snapshot is the only correct recovery.
fn on_full_state(ctx: &BusCtx, downloads: Vec<DownloadSummary>) {
    push_store_update(ctx, move |store| store.replace_all(downloads), None);
}

/// CDN speedtest progress.
fn on_cdn_progress(ctx: &BusCtx, phase: String, current: u64, total: u64) {
    let lang = ctx.lang();
    let ui_weak = ctx.ui_weak.clone();
    let _ = slint::invoke_from_event_loop(move || {
        with_ui(&ui_weak, |ui| {
            let labs = ui.global::<LabsState>();
            let mut form = labs.get_labs_form();
            form.cdn_is_testing = true;
            form.cdn_status_type = SharedString::from("testing");
            form.cdn_status_label = SharedString::from(i18n::format_cdn_status_label(true, lang));
            form.cdn_phase_label = SharedString::from(i18n::cdn_phase_label(&phase, lang));
            if total > 0 {
                form.cdn_progress_percent =
                    (current as f32 / total as f32 * 100.0).clamp(0.0, 100.0);
                form.cdn_progress_label = SharedString::from(format!("{current} / {total}"));
            }
            labs.set_labs_form(form);
        });
    });
}

/// CDN speedtest finished (ready, failed or cleared).
fn on_cdn_complete(
    ctx: &BusCtx,
    state: String,
    active_ip: Option<String>,
    active_speed_mbps: Option<f64>,
) {
    let lang = ctx.lang();
    let is_ready = state == "Ready" || state == "ready";
    let is_error = state.starts_with("Error") || state == "error";
    let err_msg = if is_error {
        state.strip_prefix("Error: ").unwrap_or(&state).to_string()
    } else {
        String::new()
    };

    let ui_weak = ctx.ui_weak.clone();
    let err_for_ui = err_msg.clone();
    let ip_for_ui = active_ip.clone();
    let _ = slint::invoke_from_event_loop(move || {
        with_ui(&ui_weak, |ui| {
            let labs = ui.global::<LabsState>();
            let mut form = labs.get_labs_form();
            form.cdn_is_testing = false;
            let (status_type, status_label) = if is_ready {
                ("ready", i18n::cdn_ready_label(lang))
            } else if is_error {
                ("error", i18n::cdn_test_failed_label(lang))
            } else {
                ("idle", i18n::cdn_idle_label(lang))
            };
            form.cdn_status_type = SharedString::from(status_type);
            form.cdn_status_label = SharedString::from(status_label);
            if is_ready {
                form.cdn_last_error = SharedString::default();
            } else if is_error {
                form.cdn_last_error = SharedString::from(&err_for_ui);
            }
            if let Some(ip) = ip_for_ui {
                form.cdn_active_ip = SharedString::from(ip);
            }
            if let Some(speed) = active_speed_mbps {
                form.cdn_active_speed_text = SharedString::from(format!("{speed:.2} MB/s"));
            }
            labs.set_labs_form(form);
        });
    });

    if is_ready {
        push_toast(
            &ctx.ui_weak,
            &ctx.toast_queue,
            i18n::format_toast_cdn_test_done(active_ip.as_deref(), lang),
            "success",
            Duration::from_secs(5),
        );
    } else if is_error {
        let msg = if err_msg.is_empty() {
            i18n::cdn_test_failed_label(lang)
        } else {
            &err_msg
        };
        push_toast(
            &ctx.ui_weak,
            &ctx.toast_queue,
            i18n::format_toast_cdn_test_failed(msg, lang),
            "error",
            Duration::from_secs(6),
        );
    }
}

/// A core warning (mirror failover, disk full, anti-leech bans, …).
///
/// Duplicates are collapsed within a short window because anti-leech bans
/// arrive one per peer.
fn on_warning(ctx: &BusCtx, dedup: &mut WarningDedup, id: String, message: String) {
    if !dedup.should_show(&id, &message) {
        return;
    }
    if id == "system" && message == limedl_types::event_bus::WARNING_ARIA2_SHUTDOWN_REQUESTED {
        let lang = ctx.store.lock().language();
        push_toast(
            &ctx.ui_weak,
            &ctx.toast_queue,
            i18n::format_warning_aria2_shutdown(lang).to_string(),
            "warning",
            Duration::from_secs(6),
        );
        return;
    }
    let file_name = ctx
        .store
        .lock()
        .get_summary(&id)
        .map(|summary| summary.file_name);
    let text = match file_name {
        Some(name) if !name.is_empty() => i18n::format_warning_with_file(&name, &message),
        _ => message,
    };
    push_toast(
        &ctx.ui_weak,
        &ctx.toast_queue,
        text,
        "warning",
        Duration::from_secs(6),
    );
}

pub fn start_event_bus_listener(ctx: &AppContext, rx: EventReceiver) {
    let bus = BusCtx {
        ui_weak: ctx.ui_weak.clone(),
        store: ctx.store.clone(),
        active_inspector_id: ctx.active_inspector_id.clone(),
        toast_queue: ctx.toast_queue.clone(),
        dispatcher: ctx.dispatcher.clone(),
    };

    tokio::spawn(async move {
        let (mut lifecycle_rx, mut progress_rx) = rx.into_parts();
        let mut warning_dedup = WarningDedup::new();
        loop {
            tokio::select! {
                biased;
                event = lifecycle_rx.recv() => match event {
                    Ok(DownloadEvent::Updated { summary }) => on_updated(&bus, *summary).await,
                    Ok(DownloadEvent::CdnComplete {
                        state,
                        active_ip,
                        active_speed_mbps,
                    }) => on_cdn_complete(&bus, state, active_ip, active_speed_mbps),
                    Ok(DownloadEvent::Warning { id, message }) => {
                        on_warning(&bus, &mut warning_dedup, id, message);
                    }
                    // Aria2 compatibility notifications are pushed by the Aria2 RPC
                    // server straight to connected aria2 clients (AriaNg / Motrix);
                    // the native UI has no surface for them.
                    Ok(DownloadEvent::Aria2Notification { .. })
                    | Ok(DownloadEvent::Progress { .. })
                    | Ok(DownloadEvent::CdnProgress { .. }) => {}
                    // The lifecycle broadcast channel dropped state transitions faster
                    // than this task could drain them. Resynchronize the whole list
                    // from the engine instead of leaving the UI stuck on old state.
                    Err(tokio::sync::broadcast::error::RecvError::Lagged(n)) => {
                        tracing::warn!(
                            "UI event listener lagged by {n} lifecycle events; resyncing from the engine"
                        );
                        match bus.dispatcher.list().await {
                            Ok(downloads) => on_full_state(&bus, downloads),
                            Err(error) => {
                                tracing::warn!("UI resync after lag failed: {error:#}");
                            }
                        }
                    }
                    Err(tokio::sync::broadcast::error::RecvError::Closed) => break,
                },
                event = progress_rx.recv() => match event {
                    Ok(DownloadEvent::Progress { progress }) => on_progress(&bus, progress),
                    Ok(DownloadEvent::CdnProgress {
                        phase,
                        current,
                        total,
                    }) => on_cdn_progress(&bus, phase, current, total),
                    Ok(_) => {}
                    // High-frequency progress ticks are ephemeral: skipping stale
                    // intermediate ticks on lag is benign and does not require a
                    // full engine resync.
                    Err(tokio::sync::broadcast::error::RecvError::Lagged(n)) => {
                        tracing::debug!(
                            "UI progress listener skipped {n} stale progress ticks"
                        );
                    }
                    Err(tokio::sync::broadcast::error::RecvError::Closed) => break,
                },
            }
        }
    });
}
