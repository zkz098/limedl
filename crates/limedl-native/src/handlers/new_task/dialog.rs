//! New-task dialog lifecycle: open / reset, checksum probe, torrent file
//! selection and the native file pickers.

use std::sync::Arc;

use parking_lot::Mutex;
use slint::{ComponentHandle, SharedString};

use limedl_types::types::TorrentFileEntry;

use crate::bridge::{self, ClipboardPayload, TaskStore};
use crate::context::AppContext;
use crate::handlers::common::{read_ui, with_ui};
use crate::handlers::new_task::{
    apply_aria2_input, preview_torrent, push_torrent_items, reset_transient_state, spawn_probe,
};
use crate::i18n;
use crate::{MainActions, MainWindow, NewTaskState};
use limedl_core::dispatcher::Dispatcher;

pub fn register(ctx: &AppContext) {
    let ui = &ctx.ui;
    let nt = ui.global::<NewTaskState>();

    // Open New Task Dialog
    {
        let ui_weak = ctx.ui_weak.clone();
        let store = ctx.store.clone();
        nt.on_open_new_task_dialog(move || {
            open_dialog(ui_weak.clone(), store.clone());
        });
    }

    {
        let ui_weak = ctx.ui_weak.clone();
        nt.on_close_new_task_dialog(move || {
            with_ui(&ui_weak, |ui| {
                ui.global::<NewTaskState>().set_show_new_task_dialog(false);
            });
        });
    }

    // A pasted `aria2c` command line fills the URL plus `--out` / `--dir` /
    // `--header` / `--checksum`. Only user edits reach here, never the URL the
    // parser writes back.
    {
        let ui_weak = ctx.ui_weak.clone();
        let store = ctx.store.clone();
        nt.on_new_task_url_changed(move |text| {
            with_ui(&ui_weak, |ui| {
                let lang = store.lock().language();
                if !apply_aria2_input(&ui, &text, lang) {
                    // No longer an aria2 command: drop the Cookie it contributed
                    // so it is never sent to a different host. The filename and
                    // checksum stay in their (visible, editable) fields.
                    let nt = ui.global::<NewTaskState>();
                    nt.set_new_task_headers(SharedString::default());
                    nt.set_new_task_aria2_hint(SharedString::default());
                }
            });
        });
    }

    // Reset the checksum probe: the dialog calls this whenever the URL is
    // edited, because a detected hash is only valid for the URL it was probed
    // against.
    {
        let ui_weak = ctx.ui_weak.clone();
        nt.on_reset_new_task_probe(move || {
            with_ui(&ui_weak, |ui| {
                let nt = ui.global::<NewTaskState>();
                if nt.get_new_task_probe_state().as_str() != "idle" {
                    nt.set_new_task_probe_state("idle".into());
                    nt.set_new_task_probe_status_text(SharedString::default());
                    let probe_hash = nt.get_new_task_probe_hash();
                    if !probe_hash.is_empty() && nt.get_new_task_checksum() == probe_hash {
                        nt.set_new_task_checksum(SharedString::default());
                    }
                    nt.set_new_task_probe_hash(SharedString::default());
                }
            });
        });
    }

    // Manual probe of `.sha256` / `SHA256SUMS` for the entered HTTP link
    {
        let ui_weak = ctx.ui_weak.clone();
        let dispatcher = ctx.dispatcher.clone();
        let store = ctx.store.clone();
        nt.on_probe_new_task_checksum(move || {
            probe_checksum(ui_weak.clone(), dispatcher.clone(), store.clone());
        });
    }

    register_file_selection(
        ui,
        &ctx.ui_weak,
        &ctx.new_task_torrent_entries,
        &ctx.new_task_torrent_included,
    );

    // Pick Torrent File (Native Dialog) + start file pre-selection preview
    {
        let ui_weak = ctx.ui_weak.clone();
        let dispatcher = ctx.dispatcher.clone();
        let store = ctx.store.clone();
        let entries_cache = ctx.new_task_torrent_entries.clone();
        let included_cache = ctx.new_task_torrent_included.clone();
        ui.global::<MainActions>().on_pick_torrent_file(move || {
            pick_torrent_file(
                ui_weak.clone(),
                dispatcher.clone(),
                store.clone(),
                entries_cache.clone(),
                included_cache.clone(),
            );
        });
    }

    // Pick Save Folder (Native Dialog)
    {
        let ui_weak = ctx.ui_weak.clone();
        let store = ctx.store.clone();
        ui.global::<MainActions>().on_pick_save_folder(move || {
            let ui_weak = ui_weak.clone();
            let store = store.clone();
            tokio::spawn(async move {
                let lang = store.lock().language();
                let folder = rfd::AsyncFileDialog::new()
                    .set_title(i18n::pick_download_dir_title(lang))
                    .pick_folder()
                    .await;

                let Some(handle) = folder else {
                    return;
                };
                let path = handle.path().to_string_lossy().to_string();
                let _ = slint::invoke_from_event_loop(move || {
                    with_ui(&ui_weak, |ui| {
                        ui.global::<NewTaskState>()
                            .set_new_task_dir(SharedString::from(&path));
                    });
                });
            });
        });
    }
}

/// Reset the dialog and prefill it from the clipboard when the URL is empty.
fn open_dialog(ui_weak: slint::Weak<MainWindow>, store: Arc<Mutex<TaskStore>>) {
    with_ui(&ui_weak, |ui| {
        // Reset transient dialog state (probe / torrent preview / batch)
        let lang = store.lock().language();
        reset_transient_state(&ui);
        let nt = ui.global::<NewTaskState>();
        nt.set_new_task_batch_mode(false);
        nt.set_new_task_batch_text(SharedString::default());
        nt.set_new_task_batch_count_text(SharedString::from(i18n::format_batch_count(0, lang)));
        nt.set_new_task_batch_submitting(false);
        nt.set_new_task_batch_status_text(SharedString::default());
        nt.set_show_new_task_dialog(true);

        // Clipboard auto-fill: if the URL field is still empty, read
        // the system clipboard and prefill single link or switch to
        // batch mode.
        if nt.get_new_task_url().trim().is_empty() {
            let ui_weak = ui_weak.clone();
            let store = store.clone();
            tokio::spawn(async move {
                let Ok(mut clipboard) = arboard::Clipboard::new() else {
                    return;
                };
                let Ok(text) = clipboard.get_text() else {
                    return;
                };
                match bridge::parse_clipboard_download_text(&text) {
                    ClipboardPayload::SingleUrl(url) => {
                        let _ = slint::invoke_from_event_loop(move || {
                            with_ui(&ui_weak, |ui| {
                                let nt = ui.global::<NewTaskState>();
                                if !nt.get_new_task_url().trim().is_empty() {
                                    return;
                                }
                                nt.set_new_task_batch_mode(false);
                                let lang = store.lock().language();
                                if !apply_aria2_input(&ui, &url, lang) {
                                    nt.set_new_task_url(SharedString::from(url));
                                }
                            });
                        });
                    }
                    ClipboardPayload::BatchUrls(urls) => {
                        let _ = slint::invoke_from_event_loop(move || {
                            with_ui(&ui_weak, |ui| {
                                if ui
                                    .global::<NewTaskState>()
                                    .get_new_task_url()
                                    .trim()
                                    .is_empty()
                                {
                                    let lang = store.lock().language();
                                    crate::handlers::new_task::fill_batch(&ui, &urls, lang);
                                }
                            });
                        });
                    }
                    ClipboardPayload::Empty => {}
                }
            });
        }
    });
}

/// Validate the entered link and hand it to the checksum probe.
fn probe_checksum(
    ui_weak: slint::Weak<MainWindow>,
    dispatcher: Arc<Dispatcher>,
    store: Arc<Mutex<TaskStore>>,
) {
    let Some((url, file_name)) = read_ui(&ui_weak, |ui| {
        let nt = ui.global::<NewTaskState>();
        let mut url = nt.get_new_task_url().trim().to_string();
        if url.is_empty() {
            return None;
        }
        // A pasted aria2c command is probed against its target, not the command.
        if let Some(command) = crate::aria2_cli::parse(&url) {
            url = command.urls.first().cloned().unwrap_or_default();
        }
        let custom_name = nt.get_new_task_filename().trim().to_string();
        let file_name = (!custom_name.is_empty()).then_some(custom_name);
        let lang = store.lock().language();
        if !url.starts_with("http://") && !url.starts_with("https://") {
            nt.set_new_task_probe_state("not_http".into());
            nt.set_new_task_probe_status_text(SharedString::from(i18n::format_probe_status(
                "not_http", "", lang,
            )));
            return None;
        }
        nt.set_new_task_probe_state("probing".into());
        nt.set_new_task_probe_status_text(SharedString::from(i18n::format_probe_status(
            "probing", "", lang,
        )));
        Some((url, file_name))
    })
    .flatten() else {
        return;
    };
    spawn_probe(&ui_weak, &dispatcher, &store, url, file_name);
}

/// Open the native torrent picker and start the file-selection preview.
fn pick_torrent_file(
    ui_weak: slint::Weak<MainWindow>,
    dispatcher: Arc<Dispatcher>,
    store: Arc<Mutex<TaskStore>>,
    entries_cache: Arc<Mutex<Vec<TorrentFileEntry>>>,
    included_cache: Arc<Mutex<Vec<bool>>>,
) {
    let ui_weak = ui_weak.clone();
    let dispatcher = dispatcher.clone();
    let store = store.clone();
    let entries_cache = entries_cache.clone();
    let included_cache = included_cache.clone();
    tokio::spawn(async move {
        let lang = store.lock().language();
        let file = rfd::AsyncFileDialog::new()
            .add_filter(i18n::pick_torrent_filter(lang), &["torrent", "TORRENT"])
            .set_title(i18n::pick_torrent_title(lang))
            .pick_file()
            .await;

        let Some(handle) = file else {
            return;
        };
        let path = handle.path().to_string_lossy().to_string();
        let file_name = handle.file_name();
        {
            let ui_weak = ui_weak.clone();
            let path_for_ui = path.clone();
            let _ = slint::invoke_from_event_loop(move || {
                with_ui(&ui_weak, |ui| {
                    let nt = ui.global::<NewTaskState>();
                    nt.set_new_task_url(SharedString::from(&path_for_ui));
                    if nt.get_new_task_filename().trim().is_empty() {
                        nt.set_new_task_filename(SharedString::from(&file_name));
                    }
                });
            });
        }

        preview_torrent(
            &ui_weak,
            &dispatcher,
            &store,
            &entries_cache,
            &included_cache,
            path,
        );
    });
}

/// Torrent file checkboxes inside the dialog.
fn register_file_selection(
    ui: &MainWindow,
    ui_weak: &slint::Weak<MainWindow>,
    entries_cache: &Arc<Mutex<Vec<TorrentFileEntry>>>,
    included_cache: &Arc<Mutex<Vec<bool>>>,
) {
    let nt = ui.global::<NewTaskState>();
    {
        let ui_weak = ui_weak.clone();
        let entries_cache = entries_cache.clone();
        let included_cache = included_cache.clone();
        nt.on_toggle_new_task_file(move |idx| {
            with_ui(&ui_weak, |ui| {
                let mut included = included_cache.lock();
                let pos = idx.max(0) as usize;
                let Some(flag) = included.get_mut(pos) else {
                    return;
                };
                *flag = !*flag;
                let entries = entries_cache.lock();
                push_torrent_items(&ui, &entries, &included);
            });
        });
    }

    {
        let ui_weak = ui_weak.clone();
        let entries_cache = entries_cache.clone();
        let included_cache = included_cache.clone();
        nt.on_set_all_new_task_files(move |all| {
            with_ui(&ui_weak, |ui| {
                let mut included = included_cache.lock();
                if included.is_empty() {
                    return;
                }
                included.iter_mut().for_each(|flag| *flag = all);
                let entries = entries_cache.lock();
                push_torrent_items(&ui, &entries, &included);
            });
        });
    }
}
