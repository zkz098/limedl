use limedl_types::types::{AppSettings, ExpertSchedulerSettings};
use slint::SharedString;

use crate::SettingsFormData;
use crate::bridge::models::column_is_visible;
use crate::i18n::{self, Language};

use super::FormFields;
use super::combo;
use super::enums::{
    adaptive_profile_to_str, anti_leech_action_to_str, aria2_auth_mode_to_str,
    background_opacity_to_str, checksum_to_str, chunk_strategy_to_str, close_behavior_to_str,
    color_mode_to_str, double_click_completed_to_str, double_click_uncompleted_to_str,
    log_level_to_str, proxy_mode_to_str, queue_sort_strategy_to_str, scheduler_mode_to_str,
    theme_color_to_str,
};

/// Convert `AppSettings` and runtime modes to `SettingsFormData`.
///
/// Straightforward scalar fields are populated by [`FormFields::fill_direct`];
/// only enum/combo indices, multi-flag columns, runtime telemetry, and fallback
/// display fields are filled explicitly here.
pub fn app_settings_to_form(
    settings: &AppSettings,
    game_mode: bool,
    overclock_mode: bool,
    io_status_text: &str,
    disk_type_text: &str,
    lang: Language,
) -> SettingsFormData {
    let mut form = SettingsFormData::default();
    FormFields::fill_direct(settings, &mut form);

    fill_combo_indices(settings, &mut form, lang);
    fill_visible_columns(settings, &mut form);
    fill_special_fields(
        settings,
        &mut form,
        game_mode,
        overclock_mode,
        io_status_text,
        disk_type_text,
    );

    form
}

fn fill_combo_indices(settings: &AppSettings, form: &mut SettingsFormData, lang: Language) {
    let language_src = if settings.appearance.language.is_empty() {
        lang.as_bcp47()
    } else {
        settings.appearance.language.as_str()
    };

    form.download.download_checksum_idx = combo::idx_of(
        combo::CHECKSUMS,
        &checksum_to_str(settings.download.default_checksum),
    );
    form.appearance.appearance_color_mode_idx = combo::idx_of(
        combo::COLOR_MODES,
        &color_mode_to_str(&settings.appearance.color_mode),
    );
    form.appearance.appearance_theme_color_idx = combo::idx_of(
        combo::THEME_COLORS,
        &theme_color_to_str(&settings.appearance.theme_color),
    );
    form.appearance.appearance_background_opacity_idx = combo::idx_of(
        combo::OPACITY_PRESETS,
        &background_opacity_to_str(&settings.appearance.background_opacity),
    );
    form.appearance.appearance_language_idx = combo::idx_of(combo::LANGUAGES, language_src);
    form.appearance.appearance_close_behavior_idx = combo::idx_of(
        combo::CLOSE_BEHAVIORS,
        &close_behavior_to_str(&settings.appearance.close_behavior),
    );
    form.appearance.double_click_completed_idx = combo::idx_of(
        combo::DOUBLE_CLICK_COMPLETED,
        &double_click_completed_to_str(settings.double_click.on_completed),
    );
    form.appearance.double_click_uncompleted_idx = combo::idx_of(
        combo::DOUBLE_CLICK_UNCOMPLETED,
        &double_click_uncompleted_to_str(settings.double_click.on_uncompleted),
    );
    form.proxy.proxy_mode_idx =
        combo::idx_of(combo::PROXY_MODES, &proxy_mode_to_str(settings.proxy.mode));
    form.scheduler.scheduler_mode_idx = combo::idx_of(
        combo::SCHEDULER_MODES,
        &scheduler_mode_to_str(settings.scheduler.mode),
    );
    form.scheduler.scheduler_adaptive_profile_idx = combo::idx_of(
        combo::ADAPTIVE_PROFILES,
        &adaptive_profile_to_str(settings.scheduler.automatic.adaptive_profile),
    );
    form.scheduler.scheduler_chunk_strategy_idx = combo::idx_of(
        combo::CHUNK_STRATEGIES,
        &chunk_strategy_to_str(settings.scheduler.chunk_size_strategy),
    );
    form.scheduler.scheduler_expert_preset_idx = expert_preset_index(&settings.scheduler.expert);
    form.scheduler.scheduler_queue_sort_strategy_idx = combo::idx_of(
        combo::QUEUE_SORT_STRATEGIES,
        &queue_sort_strategy_to_str(settings.scheduler.expert.queue_sort_strategy),
    );
    form.bt.bt_anti_leech_action_idx = combo::idx_of(
        combo::ANTI_LEECH_ACTIONS,
        &anti_leech_action_to_str(settings.bt.anti_leech_action),
    );
    form.log.logging_level_idx =
        combo::idx_of(combo::LOG_LEVELS, &log_level_to_str(settings.logging.level));
    form.aria2.aria2_auth_mode_idx = combo::idx_of(
        combo::ARIA2_AUTH_MODES,
        &aria2_auth_mode_to_str(settings.aria2_rpc.auth_mode),
    );
}

fn expert_preset_index(expert: &ExpertSchedulerSettings) -> i32 {
    let key = if *expert == ExpertSchedulerSettings::preset_lan_ultra() {
        "lan_ultra"
    } else if *expert == ExpertSchedulerSettings::preset_stealth() {
        "stealth"
    } else if *expert == ExpertSchedulerSettings::preset_lossy_network() {
        "lossy_network"
    } else {
        "custom"
    };
    combo::idx_of(combo::EXPERT_PRESETS, key)
}

fn fill_visible_columns(settings: &AppSettings, form: &mut SettingsFormData) {
    let cols = &settings.appearance.visible_columns;
    let a = &mut form.appearance;
    a.appearance_column_file = column_is_visible(cols, "file");
    a.appearance_column_size = column_is_visible(cols, "size");
    a.appearance_column_downloaded = column_is_visible(cols, "downloaded");
    a.appearance_column_status = column_is_visible(cols, "status");
    a.appearance_column_progress = column_is_visible(cols, "progress");
    a.appearance_column_speed = column_is_visible(cols, "speed");
    a.appearance_column_priority = column_is_visible(cols, "priority");
    a.appearance_column_upload_speed = column_is_visible(cols, "uploadSpeed");
    a.appearance_column_seeds = column_is_visible(cols, "seeds");
    a.appearance_column_eta = column_is_visible(cols, "eta");
}

fn fill_special_fields(
    settings: &AppSettings,
    form: &mut SettingsFormData,
    game_mode: bool,
    overclock_mode: bool,
    io_status_text: &str,
    disk_type_text: &str,
) {
    form.scheduler.scheduler_min_threads_per_task = SharedString::from(
        settings
            .scheduler
            .automatic
            .min_threads_per_task
            .to_string(),
    );
    form.bt.listen_port = SharedString::from(
        settings
            .bt
            .listen_port
            .map(|p| p.to_string())
            .unwrap_or_default(),
    );
    form.aria2.aria2_port = SharedString::from(settings.aria2_rpc.port.to_string());

    form.io.game_mode = game_mode;
    form.io.overclock_mode = overclock_mode;
    form.io.io_status_text = SharedString::from(io_status_text);
    form.io.disk_type_text = SharedString::from(disk_type_text);

    let active_renderer = crate::renderer::active_name();
    form.about.app_version = SharedString::from(format!("v{}", env!("CARGO_PKG_VERSION")));
    form.about.engine_version =
        SharedString::from(format!("limedl-core v{}", env!("CARGO_PKG_VERSION")));
    form.about.arch_info = SharedString::from(i18n::format_platform_description(
        &crate::platform_win::os_description(),
        std::env::consts::ARCH,
        active_renderer,
    ));
    form.about.graphics_renderer = SharedString::from(active_renderer);
}
