use limedl_types::types::{
    AdaptiveProfile, AppSettings, BtAntiLeechAction, ChunkSizeStrategy, CloseBehavior, ColorMode,
    DoubleClickOnCompleted, DoubleClickOnUncompleted, SchedulerMode, ThemeColor,
};

use crate::SettingsFormData;
use crate::bridge::models::COLUMN_KEYS;
use crate::i18n::{self, Language};

use super::FormFields;
use super::combo;
use super::enums::{
    str_to_aria2_auth_mode, str_to_background_opacity, str_to_checksum, str_to_log_level,
    str_to_proxy_mode, str_to_queue_sort_strategy,
};

/// Update `AppSettings` from `SettingsFormData`.
///
/// Straightforward scalar fields are applied by [`FormFields::apply_direct`];
/// combo enums, column visibility lists, cross-field clamps, and zero-meaning
/// port fields are handled here after validation passes.
pub fn update_app_settings_from_form(
    settings: &mut AppSettings,
    form: &SettingsFormData,
    lang: Language,
) -> Result<(), String> {
    validate_form(form, lang)?;
    FormFields::apply_direct(settings, form);
    apply_custom_fields(settings, form);
    Ok(())
}

/// Reject non-empty but unparsable numeric fields before anything is written,
/// so a failed save leaves `settings` untouched.
fn validate_form(form: &SettingsFormData, lang: Language) -> Result<(), String> {
    FormFields::validate(form, lang)?;

    if combo::value_at(combo::PROXY_MODES, form.proxy.proxy_mode_idx) == "manual"
        && form.proxy.proxy_manual_url.trim().is_empty()
    {
        return Err(i18n::format_proxy_url_required(lang));
    }
    Ok(())
}

fn apply_custom_fields(settings: &mut AppSettings, form: &SettingsFormData) {
    if let Some(c) = str_to_checksum(combo::value_at(
        combo::CHECKSUMS,
        form.download.download_checksum_idx,
    )) {
        settings.download.default_checksum = c;
    }

    apply_appearance_custom(settings, form);
    apply_proxy_custom(settings, form);
    apply_scheduler_custom(settings, form);
    apply_bt_custom(settings, form);
    apply_log_and_aria2_custom(settings, form);
}

fn apply_appearance_custom(settings: &mut AppSettings, form: &SettingsFormData) {
    let a = &form.appearance;
    settings.appearance.color_mode =
        match combo::value_at(combo::COLOR_MODES, a.appearance_color_mode_idx) {
            "light" => ColorMode::Light,
            "dark" => ColorMode::Dark,
            _ => ColorMode::System,
        };
    settings.appearance.theme_color =
        match combo::value_at(combo::THEME_COLORS, a.appearance_theme_color_idx) {
            "amber" => ThemeColor::Amber,
            "sky" => ThemeColor::Sky,
            "violet" => ThemeColor::Violet,
            "monochrome" => ThemeColor::Monochrome,
            _ => ThemeColor::Lime,
        };
    settings.appearance.background_opacity = str_to_background_opacity(combo::value_at(
        combo::OPACITY_PRESETS,
        a.appearance_background_opacity_idx,
    ));
    settings.appearance.language =
        combo::value_at(combo::LANGUAGES, a.appearance_language_idx).to_string();
    settings.appearance.close_behavior =
        match combo::value_at(combo::CLOSE_BEHAVIORS, a.appearance_close_behavior_idx) {
            "exit" => CloseBehavior::Exit,
            _ => CloseBehavior::MinimizeToTray,
        };

    settings.appearance.visible_columns = COLUMN_KEYS
        .iter()
        .filter(|key| match **key {
            "file" => true,
            "size" => a.appearance_column_size,
            "downloaded" => a.appearance_column_downloaded,
            "status" => a.appearance_column_status,
            "progress" => a.appearance_column_progress,
            "speed" => a.appearance_column_speed,
            "priority" => a.appearance_column_priority,
            "uploadSpeed" => a.appearance_column_upload_speed,
            "seeds" => a.appearance_column_seeds,
            "eta" => a.appearance_column_eta,
            _ => false,
        })
        .map(|key| (*key).to_string())
        .collect();

    settings.double_click.on_completed =
        match combo::value_at(combo::DOUBLE_CLICK_COMPLETED, a.double_click_completed_idx) {
            "open_file" => DoubleClickOnCompleted::OpenFile,
            "open_in_explorer" => DoubleClickOnCompleted::OpenInExplorer,
            "open_download_dir" => DoubleClickOnCompleted::OpenDownloadDir,
            _ => DoubleClickOnCompleted::None,
        };
    settings.double_click.on_uncompleted = match combo::value_at(
        combo::DOUBLE_CLICK_UNCOMPLETED,
        a.double_click_uncompleted_idx,
    ) {
        "toggle_pause_resume" => DoubleClickOnUncompleted::TogglePauseResume,
        _ => DoubleClickOnUncompleted::None,
    };
}

fn apply_proxy_custom(settings: &mut AppSettings, form: &SettingsFormData) {
    if let Some(m) = str_to_proxy_mode(combo::value_at(
        combo::PROXY_MODES,
        form.proxy.proxy_mode_idx,
    )) {
        settings.proxy.mode = m;
    }
}

fn apply_scheduler_custom(settings: &mut AppSettings, form: &SettingsFormData) {
    let s = &form.scheduler;
    if let Some(m) = match combo::value_at(combo::SCHEDULER_MODES, s.scheduler_mode_idx) {
        "traditional" => Some(SchedulerMode::Traditional),
        "automatic" => Some(SchedulerMode::Automatic),
        _ => None,
    } {
        settings.scheduler.mode = m;
    }
    // Clamped against `max_threads_per_task` after `apply_direct` sets the ceiling.
    if let Ok(v) = s.scheduler_min_threads_per_task.trim().parse::<usize>() {
        settings.scheduler.automatic.min_threads_per_task =
            v.min(settings.scheduler.automatic.max_threads_per_task);
    }
    settings.scheduler.automatic.adaptive_profile =
        match combo::value_at(combo::ADAPTIVE_PROFILES, s.scheduler_adaptive_profile_idx) {
            "conservative" => AdaptiveProfile::Conservative,
            "aggressive" => AdaptiveProfile::Aggressive,
            _ => AdaptiveProfile::Balanced,
        };
    settings.scheduler.chunk_size_strategy =
        match combo::value_at(combo::CHUNK_STRATEGIES, s.scheduler_chunk_strategy_idx) {
            "fixed" => ChunkSizeStrategy::Fixed,
            _ => ChunkSizeStrategy::Adaptive,
        };
    if let Some(strat) = str_to_queue_sort_strategy(combo::value_at(
        combo::QUEUE_SORT_STRATEGIES,
        s.scheduler_queue_sort_strategy_idx,
    )) {
        settings.scheduler.expert.queue_sort_strategy = strat;
    }
}

fn apply_bt_custom(settings: &mut AppSettings, form: &SettingsFormData) {
    let b = &form.bt;
    let lp = b.listen_port.trim();
    if lp.is_empty() {
        settings.bt.listen_port = None;
    } else if let Ok(port) = lp.parse::<u16>() {
        settings.bt.listen_port = if port == 0 { None } else { Some(port) };
    }
    settings.bt.anti_leech_action =
        match combo::value_at(combo::ANTI_LEECH_ACTIONS, b.bt_anti_leech_action_idx) {
            "limit_slots" => BtAntiLeechAction::LimitSlots,
            _ => BtAntiLeechAction::Ban,
        };
}

fn apply_log_and_aria2_custom(settings: &mut AppSettings, form: &SettingsFormData) {
    if let Some(l) = str_to_log_level(combo::value_at(
        combo::LOG_LEVELS,
        form.log.logging_level_idx,
    )) {
        settings.logging.level = l;
    }
    if let Ok(v) = form.aria2.aria2_port.trim().parse::<u16>()
        && v != 0
    {
        settings.aria2_rpc.port = v;
    }
    settings.aria2_rpc.auth_mode = str_to_aria2_auth_mode(combo::value_at(
        combo::ARIA2_AUTH_MODES,
        form.aria2.aria2_auth_mode_idx,
    ))
    .unwrap_or_default();
}
