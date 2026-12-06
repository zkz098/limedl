//! Periodic background pollers: the clipboard monitor, the BT runtime status
//! pills and the inspector (peers / trackers / piece map / files).

use std::cell::RefCell;
use std::time::Duration;

use slint::{ComponentHandle, SharedString};

use limedl_types::types::TaskId;

use crate::bridge::{
    ClipboardPayload, PieceMapCache, PieceMapPalette, file_status_to_item, format_speed,
    parse_clipboard_download_text, peer_info_to_item, reconcile_or_init, summary_to_inspector_info,
    tracker_info_to_item,
};
use crate::context::AppContext;
use crate::i18n;
use crate::platform_win;
use crate::toast::push_toast;
use crate::{PeerItem, TorrentFileItem, TrackerItem};

/// Watch the system clipboard and toast when it holds a downloadable link.
pub fn start_clipboard_monitor(ctx: &AppContext) {
    let ui_weak = ctx.ui_weak.clone();
    let toast_queue = ctx.toast_queue.clone();
    let store = ctx.store.clone();
    tokio::spawn(async move {
        let mut clipboard = arboard::Clipboard::new().ok();
        let mut last_clipboard = clipboard
            .as_mut()
            .and_then(|cb| cb.get_text().ok())
            .map(|text| text.trim().to_string())
            .unwrap_or_default();

        let mut interval = tokio::time::interval(Duration::from_millis(1500));
        interval.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
        let mut vis_rx = platform_win::subscribe_window_visibility();

        loop {
            // While the window is hidden in tray, suspend completely to avoid polling.
            while !*vis_rx.borrow_and_update() {
                if vis_rx.changed().await.is_err() {
                    return;
                }
            }

            tokio::select! {
                _ = interval.tick() => {}
                res = vis_rx.changed() => {
                    if res.is_err() {
                        return;
                    }
                    continue;
                }
            }

            if !platform_win::is_window_visible() {
                continue;
            }

            if clipboard.is_none() {
                clipboard = arboard::Clipboard::new().ok();
            }
            let Some(cb) = clipboard.as_mut() else {
                continue;
            };
            let Ok(text) = cb.get_text() else {
                clipboard = None;
                continue;
            };
            let text = text.trim().to_string();
            if text.is_empty() || text == last_clipboard {
                continue;
            }
            last_clipboard = text.clone();

            match parse_clipboard_download_text(&text) {
                ClipboardPayload::SingleUrl(url) => {
                    let lang = store.lock().language();
                    // A pasted aria2c command is toasted as its target, not as
                    // the whole command line.
                    let target = crate::aria2_cli::parse(&url)
                        .and_then(|command| command.urls.into_iter().next())
                        .unwrap_or(url);
                    // Char-aware truncation: byte slicing can split a UTF-8
                    // sequence and panic.
                    let display_url = if target.chars().count() > 50 {
                        let head: String = target.chars().take(47).collect();
                        format!("{head}...")
                    } else {
                        target
                    };
                    push_toast(
                        &ui_weak,
                        &toast_queue,
                        i18n::format_detected_link(&display_url, lang),
                        "info",
                        Duration::from_secs(5),
                    );
                }
                ClipboardPayload::BatchUrls(urls) => {
                    let lang = store.lock().language();
                    push_toast(
                        &ui_weak,
                        &toast_queue,
                        i18n::format_detected_batch(urls.len(), lang),
                        "info",
                        Duration::from_secs(5),
                    );
                }
                ClipboardPayload::Empty => {}
            }
        }
    });
}

pub fn start_status_pollers(ctx: &AppContext) {
    spawn_bt_status_poller(ctx);
    spawn_inspector_poller(ctx);
}

/// BT runtime status pills (DHT nodes / upload speed / peers), matching the web
/// client's toolbar status strip. Polled slowly: the DHT node count only changes
/// gradually.
fn spawn_bt_status_poller(ctx: &AppContext) {
    let ui_weak = ctx.ui_weak.clone();
    let dispatcher = ctx.dispatcher.clone();
    tokio::spawn(async move {
        let mut interval = tokio::time::interval(Duration::from_secs(2));
        interval.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
        let mut vis_rx = platform_win::subscribe_window_visibility();

        loop {
            // While the window is hidden in tray, sleep until restored.
            while !*vis_rx.borrow_and_update() {
                if vis_rx.changed().await.is_err() {
                    return;
                }
            }

            if !platform_win::is_window_visible() {
                continue;
            }

            let status = dispatcher.bt_runtime_status();
            let ui_weak = ui_weak.clone();
            let _ = slint::invoke_from_event_loop(move || {
                let Some(ui) = ui_weak.upgrade() else {
                    return;
                };
                match status {
                    Ok(status) if status.connected => {
                        ui.set_bt_status_visible(true);
                        ui.set_bt_dht_text(SharedString::from(match status.dht_nodes {
                            Some(nodes) if status.dht_enabled => nodes.to_string(),
                            _ => "-".to_string(),
                        }));
                        ui.set_bt_upload_speed_text(SharedString::from(format_speed(
                            status.upload_speed_bytes_per_second,
                        )));
                        ui.set_bt_peers_text(SharedString::from(status.peer_count.to_string()));
                    }
                    // No BT session yet (or the backend is gone): hide the pills.
                    _ => ui.set_bt_status_visible(false),
                }
            });

            tokio::select! {
                _ = interval.tick() => {}
                res = vis_rx.changed() => {
                    if res.is_err() {
                        return;
                    }
                }
            }
        }
    });
}

/// Inspector polling: peers, trackers, piece map and file list of the task the
/// inspector is currently showing.
fn spawn_inspector_poller(ctx: &AppContext) {
    let ui_weak = ctx.ui_weak.clone();
    let dispatcher = ctx.dispatcher.clone();
    let active_inspector_id = ctx.active_inspector_id.clone();
    let store = ctx.store.clone();

    tokio::spawn(async move {
        let mut interval = tokio::time::interval(Duration::from_millis(1000));
        interval.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
        let mut vis_rx = platform_win::subscribe_window_visibility();

        loop {
            // While the window is hidden in tray, sleep until restored.
            while !*vis_rx.borrow_and_update() {
                if vis_rx.changed().await.is_err() {
                    return;
                }
            }

            if platform_win::is_window_visible() {
                poll_inspector_once(&ui_weak, &dispatcher, &active_inspector_id, &store);
            }

            tokio::select! {
                _ = interval.tick() => {}
                res = vis_rx.changed() => {
                    if res.is_err() {
                        return;
                    }
                }
            }
        }
    });
}

fn poll_inspector_once(
    ui_weak: &slint::Weak<crate::MainWindow>,
    dispatcher: &limedl_core::dispatcher::Dispatcher,
    active_inspector_id: &parking_lot::Mutex<Option<String>>,
    store: &parking_lot::Mutex<crate::bridge::TaskStore>,
) {
    let Some(task_id_str) = active_inspector_id.lock().clone() else {
        return;
    };
    let Ok(task_id) = TaskId::from_wire_string(&task_id_str) else {
        return;
    };
    let (summary, lang) = {
        let guard = store.lock();
        (guard.get_summary(&task_id_str), guard.language())
    };
    let Some(summary) = summary else {
        return;
    };

    let inspector_info = summary_to_inspector_info(&summary, lang);
    if summary.kind != limedl_types::types::TaskKind::Bt {
        let ui_weak = ui_weak.clone();
        let _ = slint::invoke_from_event_loop(move || {
            if let Some(ui) = ui_weak.upgrade() {
                ui.set_inspector_info(inspector_info);
            }
        });
        return;
    }

    let peers = dispatcher.bt_get_peers(&task_id).unwrap_or_default();
    let trackers = dispatcher.bt_get_trackers(&task_id).unwrap_or_default();
    let pieces = dispatcher.bt_get_pieces(&task_id).unwrap_or_default();
    let files = dispatcher.bt_get_files(&task_id).unwrap_or_default();

    let peer_items: Vec<PeerItem> = peers.iter().map(peer_info_to_item).collect();
    let tracker_items: Vec<TrackerItem> = trackers.iter().map(tracker_info_to_item).collect();
    let file_items: Vec<TorrentFileItem> = files.iter().map(file_status_to_item).collect();

    let ui_weak = ui_weak.clone();
    let _ = slint::invoke_from_event_loop(move || {
        if let Some(ui) = ui_weak.upgrade() {
            apply_bt_inspector_snapshot(
                &ui,
                &task_id_str,
                inspector_info,
                peer_items,
                tracker_items,
                &pieces,
                file_items,
                lang,
            );
        }
    });
}

#[allow(clippy::too_many_arguments)]
fn apply_bt_inspector_snapshot(
    ui: &crate::MainWindow,
    task_id: &str,
    inspector_info: crate::InspectorInfo,
    peer_items: Vec<PeerItem>,
    tracker_items: Vec<TrackerItem>,
    pieces: &[limedl_types::types::BtPieceInfo],
    file_items: Vec<TorrentFileItem>,
    lang: crate::i18n::Language,
) {
    thread_local! {
        static PIECE_MAP_CACHE: RefCell<PieceMapCache> = RefCell::new(PieceMapCache::default());
    }

    let palette = PieceMapPalette::from_theme(&ui.global::<crate::Theme>());
    let updated_piece_map = PIECE_MAP_CACHE.with(|cache| {
        cache
            .borrow_mut()
            .update_if_changed(task_id, pieces, lang, palette)
    });

    ui.set_inspector_info(inspector_info);
    if let Some(new_peers) = reconcile_or_init(
        &ui.get_inspector_peers(),
        |p: &PeerItem| p.address.clone(),
        peer_items,
    ) {
        ui.set_inspector_peers(new_peers);
    }
    if let Some(new_trackers) = reconcile_or_init(
        &ui.get_inspector_trackers(),
        |t: &TrackerItem| t.url.clone(),
        tracker_items,
    ) {
        ui.set_inspector_trackers(new_trackers);
    }
    if let Some((piece_map_image, piece_count_text)) = updated_piece_map {
        ui.set_inspector_piece_map(piece_map_image);
        ui.set_inspector_pieces_count_text(SharedString::from(piece_count_text));
    }
    if let Some(new_files) = reconcile_or_init(
        &ui.get_inspector_files(),
        |f: &TorrentFileItem| f.index,
        file_items,
    ) {
        ui.set_inspector_files(new_files);
    }
}
