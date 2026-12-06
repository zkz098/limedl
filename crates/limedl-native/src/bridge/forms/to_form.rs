use limedl_types::types::{AppSettings, ExpertSchedulerSettings};
use slint::SharedString;

use crate::bridge::models::column_is_visible;
use crate::i18n::{self, Language};
use crate::{
    AboutFormData, AppearanceFormData, Aria2FormData, BtFormData, DownloadFormData, IoFormData,
    LogFormData, ProxyFormData, SchedulerFormData, SettingsFormData,
};

use super::combo;
use super::enums::{
    adaptive_profile_to_str, anti_leech_action_to_str, aria2_auth_mode_to_str,
    background_opacity_to_str, checksum_to_str, chunk_strategy_to_str, close_behavior_to_str,
    color_mode_to_str, double_click_completed_to_str, double_click_uncompleted_to_str,
    log_level_to_str, proxy_mode_to_str, queue_sort_strategy_to_str, scheduler_mode_to_str,
    theme_color_to_str,
};

fn format_kib_or_zero(bytes: u64) -> SharedString {
    if bytes > 0 {
        SharedString::from((bytes / 1024).to_string())
    } else {
        SharedString::from("0")
    }
}

fn format_non_zero_f64(v: f64) -> SharedString {
    if v == 0.0 {
        SharedString::from("0")
    } else {
        SharedString::from(v.to_string())
    }
}

/// Convert `AppSettings` and runtime modes to `SettingsFormData`.
pub fn app_settings_to_form(
    settings: &AppSettings,
    game_mode: bool,
    overclock_mode: bool,
    io_status_text: &str,
    disk_type_text: &str,
    lang: Language,
) -> SettingsFormData {
    let language_src = if settings.appearance.language.is_empty() {
        lang.as_bcp47()
    } else {
        settings.appearance.language.as_str()
    };

    SettingsFormData {
        download: DownloadFormData {
            default_download_dir: SharedString::from(&settings.download.default_download_dir),
            max_parallel_tasks: SharedString::from(
                settings
                    .scheduler
                    .traditional
                    .max_parallel_tasks
                    .to_string(),
            ),
            global_speed_limit_kb: format_kib_or_zero(settings.global_speed_limit_bps),
            download_max_retries: SharedString::from(
                settings.download.default_max_retries.to_string(),
            ),
            download_checksum_idx: combo::idx_of(
                combo::CHECKSUMS,
                &checksum_to_str(settings.download.default_checksum),
            ),
            download_auto_detect_sha256: settings.download.auto_detect_sha256,
            download_user_agent: SharedString::from(&settings.download.default_user_agent),
        },
        appearance: AppearanceFormData {
            appearance_color_mode_idx: combo::idx_of(
                combo::COLOR_MODES,
                &color_mode_to_str(&settings.appearance.color_mode),
            ),
            appearance_theme_color_idx: combo::idx_of(
                combo::THEME_COLORS,
                &theme_color_to_str(&settings.appearance.theme_color),
            ),
            appearance_background_opacity_idx: combo::idx_of(
                combo::OPACITY_PRESETS,
                &background_opacity_to_str(&settings.appearance.background_opacity),
            ),
            appearance_language_idx: combo::idx_of(combo::LANGUAGES, language_src),
            appearance_close_behavior_idx: combo::idx_of(
                combo::CLOSE_BEHAVIORS,
                &close_behavior_to_str(&settings.appearance.close_behavior),
            ),
            appearance_show_detail_info: settings.appearance.show_detail_info,
            appearance_compact_view: settings.appearance.compact_view,
            appearance_column_file: column_is_visible(&settings.appearance.visible_columns, "file"),
            appearance_column_size: column_is_visible(&settings.appearance.visible_columns, "size"),
            appearance_column_downloaded: column_is_visible(
                &settings.appearance.visible_columns,
                "downloaded",
            ),
            appearance_column_status: column_is_visible(
                &settings.appearance.visible_columns,
                "status",
            ),
            appearance_column_progress: column_is_visible(
                &settings.appearance.visible_columns,
                "progress",
            ),
            appearance_column_speed: column_is_visible(
                &settings.appearance.visible_columns,
                "speed",
            ),
            appearance_column_priority: column_is_visible(
                &settings.appearance.visible_columns,
                "priority",
            ),
            appearance_column_upload_speed: column_is_visible(
                &settings.appearance.visible_columns,
                "uploadSpeed",
            ),
            appearance_column_seeds: column_is_visible(
                &settings.appearance.visible_columns,
                "seeds",
            ),
            appearance_column_eta: column_is_visible(&settings.appearance.visible_columns, "eta"),
            autostart: settings.autostart,
            prevent_sleep: settings.power.prevent_sleep,
            notifications_enabled: settings.notifications.enabled,
            double_click_completed_idx: combo::idx_of(
                combo::DOUBLE_CLICK_COMPLETED,
                &double_click_completed_to_str(settings.double_click.on_completed),
            ),
            double_click_uncompleted_idx: combo::idx_of(
                combo::DOUBLE_CLICK_UNCOMPLETED,
                &double_click_uncompleted_to_str(settings.double_click.on_uncompleted),
            ),
            max_in_memory_downloads: SharedString::from(
                settings.max_in_memory_downloads.to_string(),
            ),
        },
        proxy: ProxyFormData {
            proxy_mode_idx: combo::idx_of(
                combo::PROXY_MODES,
                &proxy_mode_to_str(settings.proxy.mode),
            ),
            proxy_manual_url: SharedString::from(&settings.proxy.manual_url),
        },
        scheduler: SchedulerFormData {
            scheduler_mode_idx: combo::idx_of(
                combo::SCHEDULER_MODES,
                &scheduler_mode_to_str(settings.scheduler.mode),
            ),
            scheduler_max_parallel_threads: SharedString::from(
                settings
                    .scheduler
                    .automatic
                    .max_parallel_threads
                    .to_string(),
            ),
            scheduler_max_threads_per_task: SharedString::from(
                settings
                    .scheduler
                    .automatic
                    .max_threads_per_task
                    .to_string(),
            ),
            scheduler_min_threads_per_task: SharedString::from(
                settings
                    .scheduler
                    .automatic
                    .min_threads_per_task
                    .to_string(),
            ),
            scheduler_adaptive_profile_idx: combo::idx_of(
                combo::ADAPTIVE_PROFILES,
                &adaptive_profile_to_str(settings.scheduler.automatic.adaptive_profile),
            ),
            scheduler_chunk_strategy_idx: combo::idx_of(
                combo::CHUNK_STRATEGIES,
                &chunk_strategy_to_str(settings.scheduler.chunk_size_strategy),
            ),
            scheduler_tail_sprint: settings.scheduler.tail_sprint_enabled,
            scheduler_connection_warmup: settings.scheduler.connection_warmup_enabled,
            scheduler_expert_mode: settings.scheduler.expert_mode,
            scheduler_expert_preset_idx: if settings.scheduler.expert
                == ExpertSchedulerSettings::preset_lan_ultra()
            {
                combo::idx_of(combo::EXPERT_PRESETS, "lan_ultra")
            } else if settings.scheduler.expert == ExpertSchedulerSettings::preset_stealth() {
                combo::idx_of(combo::EXPERT_PRESETS, "stealth")
            } else if settings.scheduler.expert == ExpertSchedulerSettings::preset_lossy_network() {
                combo::idx_of(combo::EXPERT_PRESETS, "lossy_network")
            } else {
                combo::idx_of(combo::EXPERT_PRESETS, "custom")
            },
            scheduler_tick_ms: SharedString::from(
                settings.scheduler.expert.scheduler_tick_ms.to_string(),
            ),
            scheduler_max_connections_per_host: SharedString::from(
                settings
                    .scheduler
                    .expert
                    .max_connections_per_host
                    .to_string(),
            ),
            scheduler_queue_sort_strategy_idx: combo::idx_of(
                combo::QUEUE_SORT_STRATEGIES,
                &queue_sort_strategy_to_str(settings.scheduler.expert.queue_sort_strategy),
            ),
            scheduler_aimd_degrade_threshold: SharedString::from(format!(
                "{:.2}",
                settings.scheduler.expert.aimd_degrade_threshold
            )),
            scheduler_aimd_increase_threshold: SharedString::from(format!(
                "{:.2}",
                settings.scheduler.expert.aimd_increase_threshold
            )),
            scheduler_aimd_severe_drop_threshold: SharedString::from(format!(
                "{:.2}",
                settings.scheduler.expert.aimd_severe_drop_threshold
            )),
            scheduler_aimd_cooldown_secs: SharedString::from(
                settings.scheduler.expert.aimd_cooldown_secs.to_string(),
            ),
            scheduler_aimd_samples_needed: SharedString::from(
                settings.scheduler.expert.aimd_samples_needed.to_string(),
            ),
            scheduler_aimd_probe_stable_cycles: SharedString::from(
                settings
                    .scheduler
                    .expert
                    .aimd_probe_stable_cycles
                    .to_string(),
            ),
            scheduler_aimd_decrease_factor: SharedString::from(format!(
                "{:.2}",
                settings.scheduler.expert.aimd_decrease_factor
            )),
            scheduler_aimd_step_ratio: SharedString::from(format!(
                "{:.2}",
                settings.scheduler.expert.aimd_step_ratio
            )),
            scheduler_aimd_oscillation_threshold: SharedString::from(
                settings
                    .scheduler
                    .expert
                    .aimd_oscillation_threshold
                    .to_string(),
            ),
            scheduler_aimd_hysteresis_multiplier: SharedString::from(
                settings
                    .scheduler
                    .expert
                    .aimd_hysteresis_multiplier
                    .to_string(),
            ),
            scheduler_custom_chunk_size_mb: SharedString::from(
                settings.scheduler.expert.custom_chunk_size_mb.to_string(),
            ),
            scheduler_tail_sprint_stall_window_secs: SharedString::from(
                settings
                    .scheduler
                    .expert
                    .tail_sprint_stall_window_secs
                    .to_string(),
            ),
            scheduler_tail_sprint_min_split_size_mb: SharedString::from(
                settings
                    .scheduler
                    .expert
                    .tail_sprint_min_split_size_mb
                    .to_string(),
            ),
            scheduler_work_steal_min_split_size_mb: SharedString::from(
                settings
                    .scheduler
                    .expert
                    .work_steal_min_split_size_mb
                    .to_string(),
            ),
            scheduler_connect_timeout_secs: SharedString::from(
                settings.scheduler.expert.connect_timeout_secs.to_string(),
            ),
            scheduler_read_timeout_secs: SharedString::from(
                settings.scheduler.expert.read_timeout_secs.to_string(),
            ),
            scheduler_pool_max_idle_per_host: SharedString::from(
                settings.scheduler.expert.pool_max_idle_per_host.to_string(),
            ),
            scheduler_tcp_keepalive_secs: SharedString::from(
                settings.scheduler.expert.tcp_keepalive_secs.to_string(),
            ),
            scheduler_retry_backoff_base_ms: SharedString::from(
                settings.scheduler.expert.retry_backoff_base_ms.to_string(),
            ),
            scheduler_retry_backoff_max_ms: SharedString::from(
                settings.scheduler.expert.retry_backoff_max_ms.to_string(),
            ),
            scheduler_retry_backoff_jitter_percent: SharedString::from(
                settings
                    .scheduler
                    .expert
                    .retry_backoff_jitter_percent
                    .to_string(),
            ),
        },
        bt: BtFormData {
            bt_lightweight_mode: settings.bt.lightweight_mode,
            bt_max_downloads: SharedString::from(settings.bt.max_downloads.to_string()),
            dht_enabled: settings.bt.dht_enabled,
            listen_port: SharedString::from(
                settings
                    .bt
                    .listen_port
                    .map(|p| p.to_string())
                    .unwrap_or_default(),
            ),
            max_bt_connections: SharedString::from(settings.bt.max_peers_per_torrent.to_string()),
            tracker_url: SharedString::from(&settings.bt.tracker_list_url),
            bt_upnp_enabled: settings.bt.upnp_enabled,
            bt_ipv6_enabled: settings.bt.enable_ipv6,
            bt_utp_enabled: settings.bt.enable_utp,
            bt_global_download_rate_limit_kb: format_kib_or_zero(
                settings.bt.global_download_rate_limit,
            ),
            bt_global_upload_rate_limit_kb: format_kib_or_zero(
                settings.bt.global_upload_rate_limit,
            ),
            bt_pause_upload_when_limit: settings.bt.pause_upload_when_limit_reached,
            bt_upload_limit_kb: format_kib_or_zero(settings.bt.upload_limit_bytes),
            bt_upload_ratio_limit: format_non_zero_f64(settings.bt.upload_ratio_limit),
            bt_anti_leech_enabled: settings.bt.anti_leech_enabled,
            bt_anti_leech_action_idx: combo::idx_of(
                combo::ANTI_LEECH_ACTIONS,
                &anti_leech_action_to_str(settings.bt.anti_leech_action),
            ),
            bt_anti_leech_grace_secs: SharedString::from(
                settings.bt.anti_leech_grace_secs.to_string(),
            ),
            bt_anti_leech_ratio: format_non_zero_f64(settings.bt.anti_leech_ratio),
            bt_anti_leech_ban_secs: SharedString::from(settings.bt.anti_leech_ban_secs.to_string()),
            bt_anti_leech_max_upload_slots: SharedString::from(
                settings.bt.anti_leech_max_upload_slots.to_string(),
            ),
            bt_blocklist_enabled: settings.bt.blocklist_enabled,
            bt_blocklist_path: SharedString::from(&settings.bt.blocklist_path),
        },
        io: IoFormData {
            io_buffer_limit_mb: SharedString::from(
                settings.io_baseline.buffer_limit_mb.to_string(),
            ),
            io_game_mode_buffer_mb: SharedString::from(
                settings.io_baseline.game_mode_buffer_mb.to_string(),
            ),
            io_max_parallel_hdd: SharedString::from(
                settings.io_baseline.max_parallel_hdd.to_string(),
            ),
            io_game_mode_max_parallel: SharedString::from(
                settings.io_baseline.game_mode_max_parallel.to_string(),
            ),
            io_hdd_buffer_enabled: settings.io_baseline.hdd_buffer_enabled,
            io_ssd_write_combine_mb: SharedString::from(
                settings.io_baseline.ssd_write_combine_mb.to_string(),
            ),
            game_mode,
            overclock_mode,
            io_status_text: SharedString::from(io_status_text),
            disk_type_text: SharedString::from(disk_type_text),
        },
        log: LogFormData {
            logging_enabled: settings.logging.enabled,
            logging_level_idx: combo::idx_of(
                combo::LOG_LEVELS,
                &log_level_to_str(settings.logging.level),
            ),
            logging_file_path: SharedString::from(&settings.logging.file_path),
            logging_retention_count: SharedString::from(
                settings
                    .logging
                    .retention_count
                    .map(|v| v.to_string())
                    .unwrap_or_default(),
            ),
            logging_retention_days: SharedString::from(
                settings
                    .logging
                    .retention_days
                    .map(|v| v.to_string())
                    .unwrap_or_default(),
            ),
        },
        aria2: Aria2FormData {
            aria2_enabled: settings.aria2_rpc.enabled,
            aria2_port: SharedString::from(settings.aria2_rpc.port.to_string()),
            aria2_secret: SharedString::from(settings.aria2_rpc.secret.clone().unwrap_or_default()),
            aria2_auth_mode_idx: combo::idx_of(
                combo::ARIA2_AUTH_MODES,
                &aria2_auth_mode_to_str(settings.aria2_rpc.auth_mode),
            ),
        },
        about: AboutFormData {
            app_version: SharedString::from(format!("v{}", env!("CARGO_PKG_VERSION"))),
            engine_version: SharedString::from(format!(
                "limedl-core v{}",
                env!("CARGO_PKG_VERSION")
            )),
            arch_info: SharedString::from(i18n::format_platform_description(
                &crate::platform_win::os_description(),
                std::env::consts::ARCH,
                crate::renderer::NAME,
            )),
            // Interpolated into the `@tr` core-tech line; the label comes from the one
            // place that names the renderer (`src/renderer.rs`).
            graphics_renderer: SharedString::from(crate::renderer::NAME),
        },
    }
}
