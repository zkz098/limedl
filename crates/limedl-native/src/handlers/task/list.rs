//! List view state: category / search filters, sorting, view mode and the
//! periodic background refresh.

use std::sync::Arc;

use parking_lot::Mutex;

use crate::MainWindow;
use crate::bridge::{SortField, TaskStore};
use crate::context::AppContext;
use crate::handlers::common::{mutate_store, reload_tasks, with_ui};
use crate::ui_sync::{apply_view_preferences, persist_sort_preference, refresh_ui};

fn current_visible_columns(ui: &MainWindow) -> Vec<String> {
    [
        ("file", true),
        ("size", ui.get_column_size()),
        ("downloaded", ui.get_column_downloaded()),
        ("status", ui.get_column_status()),
        ("progress", ui.get_column_progress()),
        ("speed", ui.get_column_speed()),
        ("priority", ui.get_column_priority()),
        ("uploadSpeed", ui.get_column_upload_speed()),
        ("seeds", ui.get_column_seeds()),
        ("eta", ui.get_column_eta()),
    ]
    .into_iter()
    .filter(|&(_, vis)| vis)
    .map(|(k, _)| k.to_string())
    .collect()
}

fn toggle_column_in_list(visible: &mut Vec<String>, key: &str) {
    if key.is_empty() || key == "file" {
        return;
    }
    if let Some(pos) = visible.iter().position(|c| c == key) {
        visible.remove(pos);
    } else {
        visible.push(key.to_string());
    }
    if !visible.iter().any(|c| c == "file") {
        visible.insert(0, "file".to_string());
    }
}

/// Apply a sort mutation, refresh the window and report the resulting sort
/// state. `None` means the window was already gone, so callers must not persist
/// the user's preference (it was never shown).
fn mutate_sort(
    ui: &slint::Weak<MainWindow>,
    store: &Arc<Mutex<TaskStore>>,
    f: impl FnOnce(&mut TaskStore),
) -> Option<(i32, bool)> {
    let mut guard = store.lock();
    f(&mut guard);
    let state = (guard.sort_field(), guard.sort_asc());
    let ui = ui.upgrade()?;
    refresh_ui(&ui, &guard);
    Some(state)
}

pub fn register(ctx: &AppContext) {
    let ui = &ctx.ui;
    let ui_weak = ctx.ui_weak.clone();
    let store = ctx.store.clone();
    let dispatcher = ctx.dispatcher.clone();
    // Category filter
    {
        let ui_weak = ui_weak.clone();
        let store = store.clone();
        ui.on_select_category(move |cat| {
            mutate_store(&ui_weak, &store, |store| store.set_category(cat));
            with_ui(&ui_weak, |ui| ui.set_active_category(cat));
        });
    }

    // Search query
    {
        let ui_weak = ui_weak.clone();
        let store = store.clone();
        ui.on_search_changed(move |query| {
            let query = query.to_string();
            mutate_store(&ui_weak, &store, |store| store.set_search_query(query));
        });
    }

    // Sort field & order (dropdown)
    {
        let ui_weak = ui_weak.clone();
        let store = store.clone();
        let dispatcher = dispatcher.clone();
        ui.on_set_sort_field(move |field_idx| {
            let Some((field, asc)) = mutate_sort(&ui_weak, &store, |store| {
                store.set_sort_field(SortField::from(field_idx))
            }) else {
                return;
            };
            if field != SortField::Manual as i32 {
                persist_sort_preference(&dispatcher, field, asc);
            }
        });
    }

    // Sort direction toggle (toolbar button)
    {
        let ui_weak = ui_weak.clone();
        let store = store.clone();
        let dispatcher = dispatcher.clone();
        ui.on_toggle_sort_asc(move || {
            let Some((field, asc)) = mutate_sort(&ui_weak, &store, |store| {
                store.toggle_sort_order();
            }) else {
                return;
            };
            if field != SortField::Manual as i32 {
                persist_sort_preference(&dispatcher, field, asc);
            }
        });
    }

    // Drag-and-drop manual task reordering
    {
        let ui_weak = ui_weak.clone();
        let store = store.clone();
        ui.on_reorder_task(move |data, target_id| {
            if let Ok(dragged_id) = data.plain_text() {
                mutate_store(&ui_weak, &store, |store| {
                    store.reorder_task(&dragged_id, target_id.as_str());
                });
            }
        });
    }

    // Table column header click: same field toggles the order, a new field sorts
    // ascending. Unlike the dropdown this is a transient re-sort, so it is not
    // persisted.
    {
        let ui_weak = ui_weak.clone();
        let store = store.clone();
        ui.on_table_sort_clicked(move |col_idx| {
            let _ = mutate_sort(&ui_weak, &store, |store| {
                let target_field = SortField::from(col_idx);
                if store.sort_field() == target_field as i32 {
                    store.toggle_sort_order();
                } else {
                    // `set_sort_field` alone would keep the previous direction,
                    // so clicking a new column could silently sort it descending.
                    store.apply_sort(target_field as i32, true);
                }
            });
        });
    }

    // View mode toggle (cards <-> table)
    {
        let ui_weak = ui_weak.clone();
        ui.on_toggle_view_mode(move || {
            with_ui(&ui_weak, |ui| {
                let current = ui.get_view_mode();
                ui.set_view_mode(if current == 0 { 1 } else { 0 });
            });
        });
    }

    // Background refresh timer: resynchronize the whole list from the backend.
    {
        let ui_weak = ui_weak.clone();
        let store = store.clone();
        let dispatcher = dispatcher.clone();
        ui.on_background_refresh(move || {
            reload_tasks(&ui_weak, &store, &dispatcher);
        });
    }

    // Table header column visibility toggle (persisted to appearance.visible_columns).
    {
        let ui_weak = ui_weak.clone();
        let dispatcher = dispatcher.clone();
        ui.on_toggle_table_column(move |col_key| {
            let mut updated_cols = None;
            with_ui(&ui_weak, |ui| {
                let mut cols = current_visible_columns(&ui);
                toggle_column_in_list(&mut cols, col_key.as_str());
                let mut preview_settings = limedl_types::types::AppSettings::default();
                preview_settings.appearance.compact_view = ui.get_compact_view();
                preview_settings.appearance.visible_columns = cols.clone();
                apply_view_preferences(&ui, &preview_settings);
                updated_cols = Some(cols);
            });

            if let Some(cols) = updated_cols {
                let dispatcher = dispatcher.clone();
                tokio::spawn(async move {
                    if let Err(err) = dispatcher
                        .save_settings_with(|settings| {
                            settings.appearance.visible_columns = cols;
                            Ok(())
                        })
                        .await
                    {
                        tracing::debug!("persisting column visibility failed: {err:#}");
                    }
                });
            }
        });
    }
}
