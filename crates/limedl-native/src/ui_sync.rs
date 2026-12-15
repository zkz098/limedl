use std::cell::Cell;
use std::collections::HashSet;
use std::rc::Rc;
use std::time::{Duration, Instant};

const DYNAMIC_RESORT_INTERVAL: Duration = Duration::from_millis(1000);

thread_local! {
    static LAST_DYNAMIC_RESORT: Cell<Option<Instant>> = const { Cell::new(None) };
}

use slint::{ComponentHandle, Model, ModelRc, SharedString, VecModel};

use limedl_core::dispatcher::Dispatcher;
use limedl_types::types::{
    AppSettings, BackgroundOpacityPreset, ColorMode, SortDirection, ThemeColor, UrlRewriteRule,
};

use crate::bridge::{
    Aria2ClientText, DiskTypeOverrideText, KeyedModel, SortField, SpeedLimitSlotText, TaskStore,
    app_settings_to_form, app_settings_to_labs_form, aria2_clients_from_settings,
    aria2_clients_to_slint, cdn_candidates_to_slint, column_is_visible,
    disk_override_rows_from_settings, disk_override_rows_to_slint, evaluate_url_rewrite,
    field_to_sort_key, format_disk_types_map, format_io_status, format_speed, index_is_hdd,
    reconcile_or_init, speed_limit_slots_from_settings, speed_limit_slots_to_slint,
    summary_to_task_item, url_rewrite_rules_to_slint,
};
use crate::i18n::{self, Language};
use crate::{
    ColorModePref, LabsState, MainWindow, OpacityPreset, POWER_GUARD, SettingsState, TaskItem,
    Theme, ThemeAccent, UpdateState, platform_win,
};

/// Push the table-density / column-visibility preferences into the window.
pub fn apply_view_preferences(ui: &MainWindow, settings: &AppSettings) {
    let appearance = &settings.appearance;
    ui.set_compact_view(appearance.compact_view);
    // The file-name column is always shown.
    ui.set_column_file(true);
    ui.set_column_size(column_is_visible(&appearance.visible_columns, "size"));
    ui.set_column_downloaded(column_is_visible(&appearance.visible_columns, "downloaded"));
    ui.set_column_status(column_is_visible(&appearance.visible_columns, "status"));
    ui.set_column_progress(column_is_visible(&appearance.visible_columns, "progress"));
    ui.set_column_speed(column_is_visible(&appearance.visible_columns, "speed"));
    ui.set_column_priority(column_is_visible(&appearance.visible_columns, "priority"));
    ui.set_column_upload_speed(column_is_visible(
        &appearance.visible_columns,
        "uploadSpeed",
    ));
    ui.set_column_seeds(column_is_visible(&appearance.visible_columns, "seeds"));
    ui.set_column_eta(column_is_visible(&appearance.visible_columns, "eta"));
}

/// Persist a user sort change into `appearance.sortKey` / `sortDirection`.
pub fn persist_sort_preference(dispatcher: &Dispatcher, field: i32, asc: bool) {
    let dispatcher = dispatcher.clone();
    tokio::spawn(async move {
        let key = field_to_sort_key(field);
        let dir = if asc {
            SortDirection::Asc
        } else {
            SortDirection::Desc
        };
        let current = dispatcher.get_settings_blocking().unwrap_or_default();
        if current.appearance.sort_key == key && current.appearance.sort_direction == dir {
            return;
        }
        if let Err(error) = dispatcher
            .save_settings_with(|settings| {
                settings.appearance.sort_key = key;
                settings.appearance.sort_direction = dir;
                Ok(())
            })
            .await
        {
            tracing::debug!("persisting sort preference failed: {error:#}");
        }
    });
}

/// Read the schedule editor rows out of the UI model (used before rebuilding or
/// persisting them).
pub fn read_schedule_rows(ui: &MainWindow) -> Vec<SpeedLimitSlotText> {
    ui.global::<SettingsState>()
        .get_speed_limit_slots()
        .iter()
        .map(|item| SpeedLimitSlotText {
            start_hour: item.start_hour.to_string(),
            end_hour: item.end_hour.to_string(),
            limit_kb: item.limit_kb.to_string(),
        })
        .collect()
}

/// Read the media-override rows out of the UI model (same contract as the
/// schedule rows: the model is authoritative until Save).
pub fn read_disk_override_rows(ui: &MainWindow) -> Vec<DiskTypeOverrideText> {
    ui.global::<SettingsState>()
        .get_disk_type_overrides()
        .iter()
        .map(|item| DiskTypeOverrideText {
            path: item.path.to_string(),
            is_hdd: index_is_hdd(item.media_idx),
        })
        .collect()
}

/// Push media-override rows into the UI model.
pub fn push_disk_override_rows(ui: &MainWindow, rows: &[DiskTypeOverrideText], lang: Language) {
    ui.global::<SettingsState>()
        .set_disk_type_overrides(ModelRc::new(VecModel::from(disk_override_rows_to_slint(
            rows, lang,
        ))));
}

/// Read the Aria2 client rows out of the UI model (the model is authoritative
/// until Save, like the schedule and media-override editors).
pub fn read_aria2_client_rows(ui: &MainWindow) -> Vec<Aria2ClientText> {
    ui.global::<SettingsState>()
        .get_aria2_clients()
        .iter()
        .map(|item| Aria2ClientText {
            id: item.id.to_string(),
            name: item.name.to_string(),
            token: item.token.to_string(),
            token_hash: item.token_hash.to_string(),
            created_at_ms: item.created_at_ms.parse::<i64>().unwrap_or(0),
        })
        .collect()
}

/// Push Aria2 client rows into the UI model.
pub fn push_aria2_client_rows(ui: &MainWindow, rows: &[Aria2ClientText]) {
    ui.global::<SettingsState>()
        .set_aria2_clients(ModelRc::new(VecModel::from(aria2_clients_to_slint(rows))));
}

/// Decide whether the main window must stay hidden for this launch.
pub fn should_start_hidden(
    requested_hidden: bool,
    login_launch: bool,
    setup_completed: bool,
) -> bool {
    (requested_hidden || login_launch) && setup_completed
}

/// Time window after logon in which an MSIX launch is attributed to the
/// startup task instead of the user opening the app.
pub const MSIX_LOGIN_LAUNCH_WINDOW: Duration = Duration::from_secs(150);

/// Targeted update for a single task's high-frequency progress event.
///
/// Avoids the expensive O(N log N) sorting, filtering, and bulk allocation of hundreds
/// of TaskItem structs on every 200ms progress tick. Updates the single changed row
/// in place and updates global speed text. Falls back to `refresh_ui` if the row
/// structure or dynamic sort order needs full reconciliation.
pub fn refresh_task_progress(ui: &MainWindow, store: &TaskStore, task_id: &str) {
    let total_speed = store.total_speed();
    let speed_text = if total_speed > 0.0 {
        format_speed(Some(total_speed))
    } else {
        "0 B/s".to_string()
    };
    ui.set_global_speed_text(SharedString::from(speed_text));

    let Some(summary) = store.get_summary(task_id) else {
        return;
    };

    let matches = store.task_matches(&summary);

    let model = ui.get_tasks();
    let Some(model) = model
        .as_any()
        .downcast_ref::<KeyedModel<SharedString, TaskItem>>()
    else {
        refresh_ui(ui, store);
        return;
    };

    let present = model.contains_key(task_id);

    match (matches, present) {
        (true, true) => {
            let is_dynamic_sort = matches!(
                store.sort_field_enum(),
                SortField::Speed | SortField::Progress
            );
            let should_resort = is_dynamic_sort
                && LAST_DYNAMIC_RESORT.with(|last| {
                    last.get()
                        .is_none_or(|t| t.elapsed() >= DYNAMIC_RESORT_INTERVAL)
                });
            if should_resort {
                refresh_ui(ui, store);
            } else {
                let is_selected = store.is_selected(task_id);
                let new_item = summary_to_task_item(&summary, is_selected, store.language());
                model.update_by_key(task_id, new_item);
            }
        }
        (true, false) | (false, true) => {
            refresh_ui(ui, store);
        }
        (false, false) => {}
    }
}

pub fn refresh_ui(ui: &MainWindow, store: &TaskStore) {
    LAST_DYNAMIC_RESORT.with(|last| last.set(Some(Instant::now())));
    let (all, downloading, paused, completed, failed) = store.counts();
    POWER_GUARD.update(downloading);
    ui.set_count_all(SharedString::from(all.to_string()));
    ui.set_count_downloading(SharedString::from(downloading.to_string()));
    ui.set_count_paused(SharedString::from(paused.to_string()));
    ui.set_count_completed(SharedString::from(completed.to_string()));
    ui.set_count_failed(SharedString::from(failed.to_string()));

    let total_speed = store.total_speed();
    let speed_text = if total_speed > 0.0 {
        format_speed(Some(total_speed))
    } else {
        "0 B/s".to_string()
    };
    ui.set_global_speed_text(SharedString::from(speed_text));
    ui.set_selected_count(store.selected_count() as i32);
    ui.set_sort_field(store.sort_field());
    ui.set_sort_asc(store.sort_asc());

    let items = store.filtered_items();
    apply_tasks(ui, items);
}

/// Reconcile `items` in-place into the `tasks` [`KeyedModel`].
///
/// Replacing the model instance causes Slint to destroy and recreate every row
/// component in `TaskTable` and `TaskCard`, which resets hover state (`has_hover`),
/// loses internal double-click tracking timestamps in `TouchArea`, and breaks
/// active pointer grabs (which abruptly dismisses the right-click context menu
/// if a progress event arrives before button release).
pub(crate) fn apply_tasks(ui: &MainWindow, items: Vec<TaskItem>) {
    if let Some(new_model) = reconcile_or_init(&ui.get_tasks(), |t: &TaskItem| t.id.clone(), items)
    {
        ui.set_tasks(new_model);
    }
}

pub fn refresh_settings_state(
    ui: &MainWindow,
    dispatcher: &Dispatcher,
    settings: &AppSettings,
    game_mode: bool,
    overclock_mode: bool,
    lang: Language,
) {
    let io_status_str = match dispatcher.get_io_status() {
        Ok(v) => format_io_status(&v, lang),
        Err(_) => i18n::format_io_status_not_ready(lang).to_string(),
    };
    let disk_types = dispatcher.detect_all_disk_types();
    let disk_types_str = format_disk_types_map(&disk_types, lang);
    apply_view_preferences(ui, settings);
    ui.global::<SettingsState>()
        .set_speed_limit_slots(ModelRc::new(VecModel::from(speed_limit_slots_to_slint(
            &speed_limit_slots_from_settings(settings),
            lang,
        ))));
    push_disk_override_rows(ui, &disk_override_rows_from_settings(settings), lang);
    push_aria2_client_rows(ui, &aria2_clients_from_settings(settings));

    let form_data = app_settings_to_form(
        settings,
        game_mode,
        overclock_mode,
        &io_status_str,
        &disk_types_str,
        lang,
    );

    ui.global::<SettingsState>().set_settings_form(form_data);
    ui.set_game_mode_active(game_mode);
    ui.set_overclock_mode_active(overclock_mode);
}

#[allow(clippy::too_many_arguments)]
pub fn refresh_labs_state(
    ui: &MainWindow,
    settings: &AppSettings,
    rules: &[UrlRewriteRule],
    expanded_ids: &HashSet<String>,
    test_url: &str,
    is_testing: bool,
    candidates: &[limedl_engine::cdn::speed_test::SpeedTestResult],
    lang: Language,
) {
    let (matched_rule, candidate_urls) = evaluate_url_rewrite(rules, test_url);

    let ranges_text = "173.245.48.0/20, 103.21.244.0/22, 103.22.200.0/22, 103.31.4.0/22, 141.101.64.0/18, 108.162.192.0/18, 190.93.240.0/20, 188.114.96.0/20, 197.234.240.0/22, 198.41.128.0/17, 162.158.0.0/15, 104.16.0.0/13, 104.24.0.0/14, 172.64.0.0/13, 131.0.72.0/22";

    let active_ip_str = settings
        .cdn_acceleration
        .active_ip
        .clone()
        .unwrap_or_default();
    let speed_imp = settings
        .cdn_acceleration
        .active_speed_mbps
        .map(|s| format!("+{:.1}%", (s * 0.75).min(180.0)));

    let form_data = app_settings_to_labs_form(
        settings,
        is_testing,
        i18n::format_cdn_status_label(is_testing, lang),
        if is_testing { 50.0 } else { 100.0 },
        i18n::format_cdn_phase_label(is_testing, lang),
        speed_imp.as_deref(),
        Some("-28.5 ms"),
        Some(i18n::format_cdn_default_node(lang)),
        ranges_text,
        false,
        test_url,
        &matched_rule,
        &candidate_urls,
        lang,
    );

    let labs = ui.global::<LabsState>();
    labs.set_labs_form(form_data);
    labs.set_cdn_candidates(cdn_candidates_to_slint(candidates, &active_ip_str));
    labs.set_rewrite_rules(url_rewrite_rules_to_slint(rules, expanded_ids));
}

/// Push a mutation into the self-update UI state (must run on the UI thread).
pub fn push_update_state(ui_weak: &slint::Weak<MainWindow>, mutate: impl FnOnce(&mut UpdateState)) {
    if let Some(ui) = ui_weak.upgrade() {
        let settings_state = ui.global::<SettingsState>();
        let mut st = settings_state.get_update_state();
        mutate(&mut st);
        settings_state.set_update_state(st);
    }
}

pub fn set_update_error(ui_weak: &slint::Weak<MainWindow>, msg: &str) {
    push_update_state(ui_weak, |st| {
        st.phase = "error".into();
        st.error_text = msg.into();
    });
}

pub fn refresh_renderer_info(ui: &MainWindow) {
    let active = crate::renderer::active_name();
    let settings_state = ui.global::<SettingsState>();
    let mut form = settings_state.get_settings_form();
    if form.about.graphics_renderer.as_str() == active {
        return;
    }
    form.about.graphics_renderer = SharedString::from(active);
    form.about.arch_info = SharedString::from(crate::i18n::format_platform_description(
        &platform_win::os_description(),
        std::env::consts::ARCH,
        active,
    ));
    settings_state.set_settings_form(form);
}

pub fn probe_window_renderer(ui: &MainWindow) {
    let weak = ui.as_weak();
    crate::renderer::probe_window(ui.window(), move |_| {
        let weak = weak.clone();
        let _ = slint::invoke_from_event_loop(move || {
            if let Some(ui) = weak.upgrade() {
                refresh_renderer_info(&ui);
            }
        });
    });
}

/// Design minimum the layout is tuned for, in logical pixels. Mirrors
/// `min-width`/`min-height` in `ui/appwindow.slint`; the two cannot share one
/// constant because the other side is compiled by slint-build.
const DESIGN_MIN_WIDTH: f32 = 860.0;
const DESIGN_MIN_HEIGHT: f32 = 560.0;
/// Logical allowance for the title bar and resize frame: the monitor work area
/// sizes the whole framed window, while the Slint minimum sizes the client area.
const FRAME_ALLOWANCE_WIDTH: f32 = 16.0;
const FRAME_ALLOWANCE_HEIGHT: f32 = 48.0;
/// Never lower the window's floor past this even on a tiny desktop: below it the
/// layout has nothing left to give.
const ABSOLUTE_MIN_WIDTH: f32 = 480.0;
const ABSOLUTE_MIN_HEIGHT: f32 = 320.0;

/// Keep the window's minimum size inside the monitor's work area.
///
/// `min-width`/`min-height` are *logical* pixels, and Windows at 150%/200%
/// leaves less logical work area than the design minimum: 1366x768 at 150% is
/// about 910x485 logical, 1920x1080 at 200% about 960x516. A window that cannot
/// shrink below 860x560 is then forced taller than the screen — and because the
/// main view has no window-level scroll, the rows that end up below the taskbar
/// are unreachable.
///
/// Lowering the floor to what the desktop actually offers lets the rest of the
/// pipeline (work-area clamp, maximise, the sidebar/table scroll views) produce
/// a window that is fully visible. A no-op until the native window exists, so it
/// is safe to call from the placement retry loop.
pub fn apply_window_min_size(ui: &MainWindow) {
    let Some((work_w, work_h)) = platform_win::logical_work_area(ui.window()) else {
        return;
    };
    let (min_w, min_h) = min_size_for_work_area(work_w, work_h);
    if (ui.get_min_window_width() - min_w).abs() > 0.5 {
        ui.set_min_window_width(min_w);
    }
    if (ui.get_min_window_height() - min_h).abs() > 0.5 {
        ui.set_min_window_height(min_h);
    }
}

/// The floor that fits a work area of `work_w` x `work_h` logical pixels, minus
/// the frame allowance and clamped to `[ABSOLUTE_MIN_*, DESIGN_MIN_*]`.
fn min_size_for_work_area(work_w: f32, work_h: f32) -> (f32, f32) {
    (
        (work_w - FRAME_ALLOWANCE_WIDTH).clamp(ABSOLUTE_MIN_WIDTH, DESIGN_MIN_WIDTH),
        (work_h - FRAME_ALLOWANCE_HEIGHT).clamp(ABSOLUTE_MIN_HEIGHT, DESIGN_MIN_HEIGHT),
    )
}

pub fn restore_and_show_window(ui: &MainWindow, store: Option<&TaskStore>) {
    platform_win::set_window_visible(true);
    let _ = ui.show();
    probe_window_renderer(ui);
    ui.window().set_minimized(false);
    ui.window().request_redraw();
    // Before the placement is applied: a minimum that does not fit the work area
    // makes the window manager refuse to shrink the window, which is what leaves
    // the bottom of the UI off-screen on a scaled desktop.
    apply_window_min_size(ui);
    if let Some(base_dir) = platform_win::get_base_dir() {
        platform_win::ensure_restored_window_placement(
            ui.window(),
            &base_dir,
            ui.window().is_maximized(),
        );
    }
    #[cfg(windows)]
    {
        platform_win::try_install_window_hooks(ui.window());
    }
    if let Some(s) = store {
        refresh_ui(ui, s);
    }
    platform_win::bring_to_foreground(ui.window());
}

pub fn schedule_window_placement_restore(ui: &MainWindow, base_dir: &std::path::Path) {
    apply_window_min_size(ui);
    if platform_win::ensure_restored_window_placement(
        ui.window(),
        base_dir,
        ui.window().is_maximized(),
    ) {
        apply_window_min_size(ui);
        return;
    }

    let weak = ui.as_weak();
    let base_dir = base_dir.to_path_buf();
    let timer = Rc::new(slint::Timer::default());
    let timer_for_cb = timer.clone();
    timer.start(
        slint::TimerMode::Repeated,
        Duration::from_millis(250),
        move || {
            let Some(ui) = weak.upgrade() else {
                timer_for_cb.stop();
                return;
            };
            apply_window_min_size(&ui);
            if platform_win::ensure_restored_window_placement(
                ui.window(),
                &base_dir,
                ui.window().is_maximized(),
            ) {
                // The placement may have moved the window to a monitor with a
                // different scale, so the floor is recomputed once from the
                // monitor it actually landed on.
                apply_window_min_size(&ui);
                timer_for_cb.stop();
            }
        },
    );
}

pub fn apply_appearance(ui: &MainWindow, mode: ColorMode, theme_color: ThemeColor) {
    let pref = match mode {
        ColorMode::System => ColorModePref::System,
        ColorMode::Light => ColorModePref::Light,
        ColorMode::Dark => ColorModePref::Dark,
    };
    let accent = match theme_color {
        ThemeColor::Lime => ThemeAccent::Lime,
        ThemeColor::Amber => ThemeAccent::Amber,
        ThemeColor::Sky => ThemeAccent::Sky,
        ThemeColor::Violet => ThemeAccent::Violet,
        ThemeColor::Monochrome => ThemeAccent::Monochrome,
    };
    ui.global::<Theme>().set_mode(pref);
    ui.global::<Theme>().set_accent(accent);
    ui.global::<Theme>()
        .set_font_mono(platform_mono_font().into());
    let is_dark = ui.global::<Theme>().get_dark();
    platform_win::sync_window_theme(ui.window(), is_dark);
}

fn platform_mono_font() -> &'static str {
    #[cfg(windows)]
    {
        "Consolas"
    }
    #[cfg(target_os = "macos")]
    {
        "Menlo"
    }
    #[cfg(not(any(windows, target_os = "macos")))]
    {
        "monospace"
    }
}

pub fn apply_opacity_preset(ui: &MainWindow, preset: &BackgroundOpacityPreset) {
    let slint_preset = match preset {
        BackgroundOpacityPreset::Default => OpacityPreset::Default,
        BackgroundOpacityPreset::Acrylic => OpacityPreset::Acrylic,
        BackgroundOpacityPreset::Frosted => OpacityPreset::Frosted,
    };
    ui.global::<Theme>().set_opacity_preset(slint_preset);
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The floor has to come down when the desktop is small or scaled: 1280x688
    /// (1080p at 150%) and 1024x540 (768p at 125%) are the shapes that used to
    /// force a window taller than the screen.
    #[test]
    fn the_window_floor_shrinks_to_the_work_area() {
        assert_eq!(min_size_for_work_area(1280.0, 688.0), (860.0, 560.0));
        assert_eq!(min_size_for_work_area(910.0, 485.0), (860.0, 437.0));
        assert_eq!(min_size_for_work_area(1024.0, 540.0), (860.0, 492.0));
    }

    /// It is still a floor: a big desktop gets the design minimum back, and an
    /// absurdly small one is not allowed to collapse the window to nothing.
    #[test]
    fn the_window_floor_is_bounded_on_both_sides() {
        assert_eq!(min_size_for_work_area(3840.0, 2100.0), (860.0, 560.0));
        assert_eq!(min_size_for_work_area(400.0, 300.0), (480.0, 320.0));
    }
}
