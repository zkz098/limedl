use slint::ComponentHandle;

use crate::context::AppContext;
use crate::handlers::new_task::open_new_task_with_payload;
use crate::protocol;
use crate::ui_sync::restore_and_show_window;
use crate::{MainWindow, NewTaskState};

pub fn setup_platform_integration(
    ctx: &AppContext,
    instance_claim: &crate::single_instance::InstanceClaim,
) {
    // Cross-platform single-instance activation listener: on macOS/Linux (and on
    // Windows when the secondary can't find our HWND), the secondary process
    // writes its CLI payload over a local socket to wake us up.
    {
        let ui_weak = ctx.ui_weak.clone();
        let dispatcher = ctx.dispatcher.clone();
        let store = ctx.store.clone();
        let store_activate = store.clone();
        let entries_cache = ctx.new_task_torrent_entries.clone();
        let included_cache = ctx.new_task_torrent_included.clone();
        instance_claim.listen_for_activate(move |payload| {
            let ui_weak_cl = ui_weak.clone();
            let store_for_show = store_activate.clone();
            let _ = slint::invoke_from_event_loop(move || {
                if let Some(ui) = ui_weak_cl.upgrade() {
                    restore_and_show_window(&ui, Some(&store_for_show.lock()));
                }
            });
            if let Some(p) = payload {
                open_new_task_with_payload(
                    &p,
                    &ui_weak,
                    &dispatcher,
                    &store,
                    &entries_cache,
                    &included_cache,
                );
            }
        });
    }

    #[cfg(windows)]
    setup_windows_hooks(ctx);

    setup_winit_window_hooks(ctx);

    let _ = protocol::register_protocols();
}

fn set_file_drag_hovering(ui_weak: &slint::Weak<MainWindow>, hovering: bool) {
    let ui_weak = ui_weak.clone();
    let _ = slint::invoke_from_event_loop(move || {
        if let Some(ui) = ui_weak.upgrade() {
            ui.set_file_drag_hovering(hovering);
        }
    });
}

fn setup_winit_window_hooks(ctx: &AppContext) {
    use slint::ComponentHandle;
    use slint::winit_030::{EventResult, WinitWindowAccessor, winit::event::WindowEvent};
    #[cfg(not(windows))]
    use std::cell::RefCell;
    #[cfg(not(windows))]
    use std::rc::Rc;
    #[cfg(not(windows))]
    use std::time::Duration;

    #[cfg(not(windows))]
    let pending_files: Rc<RefCell<Vec<String>>> = Rc::new(RefCell::new(Vec::new()));
    #[cfg(not(windows))]
    let flush_timer = Rc::new(slint::Timer::default());

    #[cfg(not(windows))]
    let ui_weak = ctx.ui_weak.clone();
    #[cfg(not(windows))]
    let dispatcher = ctx.dispatcher.clone();
    #[cfg(not(windows))]
    let store = ctx.store.clone();
    #[cfg(not(windows))]
    let entries_cache = ctx.new_task_torrent_entries.clone();
    #[cfg(not(windows))]
    let included_cache = ctx.new_task_torrent_included.clone();

    let ui_weak_scale = ctx.ui_weak.clone();

    ctx.ui
        .window()
        .on_winit_window_event(move |_window, event| {
            match event {
                WindowEvent::ScaleFactorChanged { .. } => {
                    let ui_weak = ui_weak_scale.clone();
                    let _ = slint::invoke_from_event_loop(move || {
                        if let Some(ui) = ui_weak.upgrade() {
                            crate::ui_sync::apply_window_min_size(&ui);
                        }
                    });
                }
                WindowEvent::HoveredFile(_) => set_file_drag_hovering(&ui_weak_scale, true),
                WindowEvent::HoveredFileCancelled => set_file_drag_hovering(&ui_weak_scale, false),
                #[cfg(not(windows))]
                WindowEvent::DroppedFile(path) => {
                    set_file_drag_hovering(&ui_weak_scale, false);
                    pending_files
                        .borrow_mut()
                        .push(path.to_string_lossy().into_owned());

                    let pending_for_timer = pending_files.clone();
                    let ui_weak_cb = ui_weak.clone();
                    let dispatcher_cb = dispatcher.clone();
                    let store_cb = store.clone();
                    let entries_cb = entries_cache.clone();
                    let included_cb = included_cache.clone();

                    // Winit delivers multi-file drops as consecutive `DroppedFile` events;
                    // coalesce them over a short 50ms window before opening the dialog.
                    flush_timer.start(
                        slint::TimerMode::SingleShot,
                        Duration::from_millis(50),
                        move || {
                            let files: Vec<String> =
                                pending_for_timer.borrow_mut().drain(..).collect();
                            if files.is_empty() {
                                return;
                            }
                            if let Some(ui) = ui_weak_cb.upgrade() {
                                restore_and_show_window(&ui, Some(&store_cb.lock()));
                            }
                            open_dropped_files(
                                &files,
                                &ui_weak_cb,
                                &dispatcher_cb,
                                &store_cb,
                                &entries_cb,
                                &included_cb,
                            );
                        },
                    );
                }
                _ => {}
            }
            EventResult::Propagate
        });
}

#[cfg(windows)]
fn setup_windows_hooks(ctx: &AppContext) {
    use crate::platform_win;
    use slint::ComponentHandle;
    use std::rc::Rc;
    use std::time::Duration;

    let main_window = &ctx.ui;
    let ui_weak = ctx.ui_weak.clone();
    let dispatcher = ctx.dispatcher.clone();
    let store = ctx.store.clone();
    let entries_cache = ctx.new_task_torrent_entries.clone();
    let included_cache = ctx.new_task_torrent_included.clone();

    let ui_weak_drop = ui_weak.clone();
    let dispatcher_drop = dispatcher.clone();
    let store_drop = store.clone();
    let entries_cache_drop = entries_cache.clone();
    let included_cache_drop = included_cache.clone();

    let on_drop = move |files: Vec<String>| {
        set_file_drag_hovering(&ui_weak_drop, false);
        let ui_weak = ui_weak_drop.clone();
        let store_for_restore = store_drop.clone();
        let _ = slint::invoke_from_event_loop(move || {
            if let Some(ui) = ui_weak.upgrade() {
                restore_and_show_window(&ui, Some(&store_for_restore.lock()));
            }
        });
        open_dropped_files(
            &files,
            &ui_weak_drop,
            &dispatcher_drop,
            &store_drop,
            &entries_cache_drop,
            &included_cache_drop,
        );
    };

    let ui_weak_copydata = ui_weak.clone();
    let dispatcher_copydata = dispatcher.clone();
    let store_copydata = store.clone();
    let entries_cache_copydata = entries_cache.clone();
    let included_cache_copydata = included_cache.clone();

    let on_copydata = move |payload: Option<String>| {
        let ui_weak = ui_weak_copydata.clone();
        let dispatcher = dispatcher_copydata.clone();
        let store = store_copydata.clone();
        let entries_cache = entries_cache_copydata.clone();
        let included_cache = included_cache_copydata.clone();
        let store_for_restore = store.clone();

        let _ = slint::invoke_from_event_loop(move || {
            if let Some(ui) = ui_weak.upgrade() {
                restore_and_show_window(&ui, Some(&store_for_restore.lock()));
                if let Some(text) = payload {
                    open_new_task_with_payload(
                        &text,
                        &ui_weak,
                        &dispatcher,
                        &store,
                        &entries_cache,
                        &included_cache,
                    );
                }
            }
        });
    };

    let ui_weak_show = ui_weak.clone();
    let store_show = store.clone();
    let on_show = move || {
        let ui_weak = ui_weak_show.clone();
        let store = store_show.clone();
        let _ = slint::invoke_from_event_loop(move || {
            if let Some(ui) = ui_weak.upgrade()
                && !ui.window().is_visible()
            {
                restore_and_show_window(&ui, Some(&store.lock()));
            }
        });
    };

    platform_win::set_callbacks(on_drop, on_copydata, on_show);
    let ui_weak_dpi = ui_weak.clone();
    platform_win::set_dpi_changed_callback(move || {
        let ui_weak = ui_weak_dpi.clone();
        let _ = slint::invoke_from_event_loop(move || {
            if let Some(ui) = ui_weak.upgrade() {
                crate::ui_sync::apply_window_min_size(&ui);
            }
        });
    });

    let hook_timer = Rc::new(slint::Timer::default());
    let timer_for_cb = hook_timer.clone();

    if !platform_win::try_install_window_hooks(main_window.window()) {
        hook_timer.start(
            slint::TimerMode::Repeated,
            Duration::from_millis(500),
            move || {
                let Some(ui) = ui_weak.upgrade() else {
                    timer_for_cb.stop();
                    return;
                };
                if platform_win::try_install_window_hooks(ui.window()) {
                    timer_for_cb.stop();
                }
            },
        );
    }
}

/// Route a multi-file drop: one file opens directly, a sole `.torrent` or
/// `.metalink`/`.meta4` among many opens that file, otherwise the whole list
/// becomes a batch.
fn open_dropped_files(
    files: &[String],
    ui_weak: &slint::Weak<MainWindow>,
    dispatcher: &std::sync::Arc<limedl_core::dispatcher::Dispatcher>,
    store: &std::sync::Arc<parking_lot::Mutex<crate::bridge::TaskStore>>,
    entries_cache: &std::sync::Arc<parking_lot::Mutex<Vec<limedl_types::types::TorrentFileEntry>>>,
    included_cache: &std::sync::Arc<parking_lot::Mutex<Vec<bool>>>,
) {
    use slint::SharedString;

    if files.len() == 1 {
        open_new_task_with_payload(
            &files[0],
            ui_weak,
            dispatcher,
            store,
            entries_cache,
            included_cache,
        );
        return;
    }
    if files.is_empty() {
        return;
    }

    if let Some(tf) = sole_file_with_suffix(files, &[".torrent"]) {
        open_new_task_with_payload(
            &tf,
            ui_weak,
            dispatcher,
            store,
            entries_cache,
            included_cache,
        );
        return;
    }
    if let Some(mf) = sole_file_with_suffix(files, &[".metalink", ".meta4"]) {
        open_new_task_with_payload(
            &mf,
            ui_weak,
            dispatcher,
            store,
            entries_cache,
            included_cache,
        );
        return;
    }

    let joined = files.join("\n");
    let count = files.len();
    let ui_for_ui = (*ui_weak).clone();
    let store_for_ui = (*store).clone();
    let _ = slint::invoke_from_event_loop(move || {
        if let Some(ui) = ui_for_ui.upgrade() {
            let lang = store_for_ui.lock().language();
            let nt = ui.global::<NewTaskState>();
            nt.set_new_task_batch_text(SharedString::from(&joined));
            nt.set_new_task_batch_mode(true);
            nt.set_new_task_batch_count_text(SharedString::from(crate::i18n::format_batch_count(
                count, lang,
            )));
            nt.set_new_task_batch_submitting(false);
            nt.set_new_task_batch_status_text(SharedString::default());
            nt.set_show_new_task_dialog(true);
        }
    });
}

/// Return the file when exactly one entry matches one of `suffixes`.
fn sole_file_with_suffix(files: &[String], suffixes: &[&str]) -> Option<String> {
    let matched: Vec<&String> = files
        .iter()
        .filter(|f| {
            let lower = f.to_lowercase();
            suffixes.iter().any(|suffix| lower.ends_with(suffix))
        })
        .collect();
    match matched.as_slice() {
        [only] => Some((*only).clone()),
        _ => None,
    }
}
