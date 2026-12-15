//! Single source of truth for the `SettingsFormData` fields and scalar mappings.
//!
//! Every field of the Slint-generated `SettingsFormData` appears exactly once in
//! `settings_form_fields!` below. The table drives:
//! - Numeric validation (`FormFields::validate`)
//! - Direct scalar bidirectional mapping (`FormFields::fill_direct` / `FormFields::apply_direct`)
//! - The completeness & round-trip contract tests in `fields_tests.rs`.

use limedl_types::types::AppSettings;
use slint::SharedString;

use crate::SettingsFormData;
use crate::i18n::{self, Language};

/// Parse a trimmed text field, skipping empty input.
fn check_parse<T: std::str::FromStr>(
    raw: &str,
    lang: Language,
    field: i18n::SettingsField,
    message: fn(Language, i18n::SettingsField, &str) -> String,
) -> Result<(), String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Ok(());
    }
    trimmed
        .parse::<T>()
        .map(|_| ())
        .map_err(|_| message(lang, field, trimmed))
}

#[cfg(test)]
fn flip_combo_index(index: i32) -> i32 {
    if index == 0 { 1 } else { 0 }
}

const BYTES_PER_SEC_PER_MBPS: u64 = 125_000;

fn format_kib_or_zero(bytes: u64) -> SharedString {
    if bytes > 0 {
        SharedString::from((bytes / 1024).to_string())
    } else {
        SharedString::from("0")
    }
}

fn format_mbps_or_zero(bps: u64) -> SharedString {
    if bps > 0 {
        SharedString::from((bps / BYTES_PER_SEC_PER_MBPS).to_string())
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

fn format_opt_u32(v: Option<u32>) -> SharedString {
    SharedString::from(v.map(|n| n.to_string()).unwrap_or_default())
}

fn apply_trimmed_str(raw: &str, dst: &mut String) {
    *dst = raw.trim().to_string();
}

fn apply_non_empty_str(raw: &str, dst: &mut String) {
    let trimmed = raw.trim();
    if !trimmed.is_empty() {
        *dst = trimmed.to_string();
    }
}

fn apply_opt_str(raw: &str, dst: &mut Option<String>) {
    let trimmed = raw.trim();
    *dst = if trimmed.is_empty() {
        None
    } else {
        Some(trimmed.to_string())
    };
}

fn apply_parsed<T: std::str::FromStr>(raw: &str, dst: &mut T) {
    if let Ok(v) = raw.trim().parse::<T>() {
        *dst = v;
    }
}

fn apply_parsed_max<T: std::str::FromStr + Ord>(raw: &str, dst: &mut T, max: T) {
    if let Ok(v) = raw.trim().parse::<T>() {
        *dst = v.min(max);
    }
}

fn apply_pos_max<T: std::str::FromStr + Ord + Default>(raw: &str, dst: &mut T, max: T) {
    if let Ok(v) = raw.trim().parse::<T>()
        && v > T::default()
    {
        *dst = v.min(max);
    }
}

fn apply_parsed_clamp<T: std::str::FromStr + Ord>(raw: &str, dst: &mut T, lo: T, hi: T) {
    if let Ok(v) = raw.trim().parse::<T>() {
        *dst = v.clamp(lo, hi);
    }
}

fn apply_pos_clamp<T: std::str::FromStr + Ord + Default>(raw: &str, dst: &mut T, lo: T, hi: T) {
    if let Ok(v) = raw.trim().parse::<T>()
        && v > T::default()
    {
        *dst = v.clamp(lo, hi);
    }
}

fn apply_kib(raw: &str, dst_bps: &mut u64) {
    if let Ok(v) = raw.trim().parse::<u64>() {
        *dst_bps = v * 1024;
    }
}

fn apply_mbps(raw: &str, dst_bps: &mut u64) {
    if let Ok(v) = raw.trim().parse::<u64>() {
        *dst_bps = v.saturating_mul(BYTES_PER_SEC_PER_MBPS);
    }
}

fn apply_opt_u32_max(raw: &str, dst: &mut Option<u32>, max: u32) {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        *dst = None;
    } else if let Ok(v) = trimmed.parse::<u32>() {
        *dst = Some(v.min(max));
    }
}

fn apply_f64_raw(raw: &str, dst: &mut f64) {
    if let Ok(v) = raw.trim().parse::<f64>() {
        *dst = v;
    }
}

fn apply_f64_clamp(raw: &str, dst: &mut f64, lo: f64, hi: f64) {
    if let Ok(v) = raw.trim().parse::<f64>() {
        *dst = v.clamp(lo, hi);
    }
}

/// Declares the field table once and generates validation, direct scalar
/// conversion, and test metadata accessors.
macro_rules! settings_form_fields {
    ($( $kind:ident $group:ident . $field:ident $(($label:ident))? $(=> $rule:ident $([$($arg:expr),*])? ($($s:ident).+))? = $sentinel:tt ; )+) => {
        pub(crate) struct FormFields;

        impl FormFields {
            /// Validate every numeric text field, skipping empty input.
            pub(crate) fn validate(
                form: &SettingsFormData,
                lang: Language,
            ) -> Result<(), String> {
                $(
                    settings_form_fields!(@validate form, lang, $kind $group . $field $(($label))?);
                )+
                Ok(())
            }

            /// Populate all straightforward scalar fields from `AppSettings`.
            pub(crate) fn fill_direct(settings: &AppSettings, form: &mut SettingsFormData) {
                $(
                    settings_form_fields!(@fill settings, form, $kind $group . $field $(=> $rule ($($s).+))?);
                )+
            }

            /// Write back all straightforward scalar fields into `AppSettings`.
            pub(crate) fn apply_direct(settings: &mut AppSettings, form: &SettingsFormData) {
                $(
                    settings_form_fields!(@apply settings, form, $kind $group . $field $(=> $rule $([$($arg),*])? ($($s).+))?);
                )+
            }

            #[cfg(test)]
            pub(crate) fn names() -> &'static [&'static str] {
                &[ $( concat!(stringify!($group), ".", stringify!($field)), )+ ]
            }

            #[cfg(test)]
            pub(crate) fn sentinel_form(base: &SettingsFormData) -> SettingsFormData {
                let mut form = SettingsFormData::default();
                $(
                    settings_form_fields!(@sent form, base, $kind $group . $field, $sentinel);
                )+
                form
            }

            #[cfg(test)]
            pub(crate) fn changed(
                base: &SettingsFormData,
                other: &SettingsFormData,
            ) -> Vec<&'static str> {
                let mut changed = Vec::new();
                $(
                    settings_form_fields!(@diff changed, base, other, $kind $group . $field);
                )+
                changed
            }
        }
    };

    // ── @validate ──
    (@validate $form:ident, $lang:ident, u16 $group:ident . $field:ident ($label:ident)) => {
        check_parse::<u16>($form.$group.$field.trim(), $lang, i18n::SettingsField::$label, i18n::format_validation_port)?;
    };
    (@validate $form:ident, $lang:ident, u32 $group:ident . $field:ident ($label:ident)) => {
        check_parse::<u32>($form.$group.$field.trim(), $lang, i18n::SettingsField::$label, i18n::format_validation_integer)?;
    };
    (@validate $form:ident, $lang:ident, usize $group:ident . $field:ident ($label:ident)) => {
        check_parse::<usize>($form.$group.$field.trim(), $lang, i18n::SettingsField::$label, i18n::format_validation_integer)?;
    };
    (@validate $form:ident, $lang:ident, u64 $group:ident . $field:ident ($label:ident)) => {
        check_parse::<u64>($form.$group.$field.trim(), $lang, i18n::SettingsField::$label, i18n::format_validation_number)?;
    };
    (@validate $form:ident, $lang:ident, f64 $group:ident . $field:ident ($label:ident)) => {
        check_parse::<f64>($form.$group.$field.trim(), $lang, i18n::SettingsField::$label, i18n::format_validation_number)?;
    };
    (@validate $form:ident, $lang:ident, $kind:ident $group:ident . $field:ident) => {};

    // ── @fill: settings -> form ──
    (@fill $s_root:ident, $f_root:ident, $kind:ident $group:ident . $field:ident) => {};
    (@fill $s_root:ident, $f_root:ident, bool $group:ident . $field:ident => direct ($($s:ident).+)) => {
        $f_root.$group.$field = $s_root.$($s).+;
    };
    (@fill $s_root:ident, $f_root:ident, str $group:ident . $field:ident => opt ($($s:ident).+)) => {
        $f_root.$group.$field = SharedString::from($s_root.$($s).+.as_deref().unwrap_or_default());
    };
    (@fill $s_root:ident, $f_root:ident, str $group:ident . $field:ident => $rule:ident ($($s:ident).+)) => {
        $f_root.$group.$field = SharedString::from($s_root.$($s).+.as_str());
    };
    (@fill $s_root:ident, $f_root:ident, f64 $group:ident . $field:ident => f64_2dp ($($s:ident).+)) => {
        $f_root.$group.$field = SharedString::from(format!("{:.2}", $s_root.$($s).+));
    };
    (@fill $s_root:ident, $f_root:ident, f64 $group:ident . $field:ident => f64_3dp ($($s:ident).+)) => {
        $f_root.$group.$field = SharedString::from(format!("{:.3}", $s_root.$($s).+));
    };
    (@fill $s_root:ident, $f_root:ident, f64 $group:ident . $field:ident => f64_nz_clamp ($($s:ident).+)) => {
        $f_root.$group.$field = format_non_zero_f64($s_root.$($s).+);
    };
    (@fill $s_root:ident, $f_root:ident, u64 $group:ident . $field:ident => kib ($($s:ident).+)) => {
        $f_root.$group.$field = format_kib_or_zero($s_root.$($s).+);
    };
    (@fill $s_root:ident, $f_root:ident, u64 $group:ident . $field:ident => mbps ($($s:ident).+)) => {
        $f_root.$group.$field = format_mbps_or_zero($s_root.$($s).+);
    };
    (@fill $s_root:ident, $f_root:ident, u32 $group:ident . $field:ident => opt_max ($($s:ident).+)) => {
        $f_root.$group.$field = format_opt_u32($s_root.$($s).+);
    };
    (@fill $s_root:ident, $f_root:ident, $kind:ident $group:ident . $field:ident => $rule:ident ($($s:ident).+)) => {
        $f_root.$group.$field = SharedString::from($s_root.$($s).+.to_string());
    };

    // ── @apply: form -> settings ──
    (@apply $s_root:ident, $f_root:ident, $kind:ident $group:ident . $field:ident) => {};
    (@apply $s_root:ident, $f_root:ident, bool $group:ident . $field:ident => direct ($($s:ident).+)) => {
        $s_root.$($s).+ = $f_root.$group.$field;
    };
    (@apply $s_root:ident, $f_root:ident, str $group:ident . $field:ident => non_empty ($($s:ident).+)) => {
        apply_non_empty_str(&$f_root.$group.$field, &mut $s_root.$($s).+);
    };
    (@apply $s_root:ident, $f_root:ident, str $group:ident . $field:ident => opt ($($s:ident).+)) => {
        apply_opt_str(&$f_root.$group.$field, &mut $s_root.$($s).+);
    };
    (@apply $s_root:ident, $f_root:ident, str $group:ident . $field:ident => direct ($($s:ident).+)) => {
        apply_trimmed_str(&$f_root.$group.$field, &mut $s_root.$($s).+);
    };
    (@apply $s_root:ident, $f_root:ident, f64 $group:ident . $field:ident => f64_2dp ($($s:ident).+)) => {
        apply_f64_raw(&$f_root.$group.$field, &mut $s_root.$($s).+);
    };
    (@apply $s_root:ident, $f_root:ident, f64 $group:ident . $field:ident => f64_3dp ($($s:ident).+)) => {
        apply_f64_raw(&$f_root.$group.$field, &mut $s_root.$($s).+);
    };
    (@apply $s_root:ident, $f_root:ident, f64 $group:ident . $field:ident => f64_nz_clamp [$lo:expr, $hi:expr] ($($s:ident).+)) => {
        apply_f64_clamp(&$f_root.$group.$field, &mut $s_root.$($s).+, $lo, $hi);
    };
    (@apply $s_root:ident, $f_root:ident, u64 $group:ident . $field:ident => kib ($($s:ident).+)) => {
        apply_kib(&$f_root.$group.$field, &mut $s_root.$($s).+);
    };
    (@apply $s_root:ident, $f_root:ident, u64 $group:ident . $field:ident => mbps ($($s:ident).+)) => {
        apply_mbps(&$f_root.$group.$field, &mut $s_root.$($s).+);
    };
    (@apply $s_root:ident, $f_root:ident, u32 $group:ident . $field:ident => opt_max [$max:expr] ($($s:ident).+)) => {
        apply_opt_u32_max(&$f_root.$group.$field, &mut $s_root.$($s).+, $max);
    };
    (@apply $s_root:ident, $f_root:ident, $kind:ident $group:ident . $field:ident => direct ($($s:ident).+)) => {
        apply_parsed(&$f_root.$group.$field, &mut $s_root.$($s).+);
    };
    (@apply $s_root:ident, $f_root:ident, $kind:ident $group:ident . $field:ident => max [$max:expr] ($($s:ident).+)) => {
        apply_parsed_max(&$f_root.$group.$field, &mut $s_root.$($s).+, $max);
    };
    (@apply $s_root:ident, $f_root:ident, $kind:ident $group:ident . $field:ident => pos_max [$max:expr] ($($s:ident).+)) => {
        apply_pos_max(&$f_root.$group.$field, &mut $s_root.$($s).+, $max);
    };
    (@apply $s_root:ident, $f_root:ident, $kind:ident $group:ident . $field:ident => clamp [$lo:expr, $hi:expr] ($($s:ident).+)) => {
        apply_parsed_clamp(&$f_root.$group.$field, &mut $s_root.$($s).+, $lo, $hi);
    };
    (@apply $s_root:ident, $f_root:ident, $kind:ident $group:ident . $field:ident => pos_clamp [$lo:expr, $hi:expr] ($($s:ident).+)) => {
        apply_pos_clamp(&$f_root.$group.$field, &mut $s_root.$($s).+, $lo, $hi);
    };

    // ── @sent & @diff (for completeness tests) ──
    (@sent $form:ident, $base:ident, display $group:ident . $field:ident, $sentinel:tt) => {};
    (@sent $form:ident, $base:ident, bool $group:ident . $field:ident, flip) => {
        $form.$group.$field = !$base.$group.$field;
    };
    (@sent $form:ident, $base:ident, idx $group:ident . $field:ident, flip) => {
        $form.$group.$field = flip_combo_index($base.$group.$field);
    };
    (@sent $form:ident, $base:ident, $kind:ident $group:ident . $field:ident, $sentinel:tt) => {
        $form.$group.$field = SharedString::from($sentinel);
    };

    (@diff $changed:ident, $base:ident, $other:ident, display $group:ident . $field:ident) => {};
    (@diff $changed:ident, $base:ident, $other:ident, $kind:ident $group:ident . $field:ident) => {
        if $base.$group.$field != $other.$group.$field {
            $changed.push(concat!(stringify!($group), ".", stringify!($field)));
        }
    };
}

settings_form_fields! {
    // ── 常规下载 ──
    str   download.default_download_dir => non_empty (download.default_download_dir) = "sentinel-download-dir";
    usize download.max_parallel_tasks (MaxParallelTasks) => pos_max[64] (scheduler.traditional.max_parallel_tasks) = "13";
    u64   download.global_speed_limit_kb (GlobalSpeedLimit) => kib (global_speed_limit_bps) = "13";
    u32   download.download_max_retries (MaxRetries) => max[100] (download.default_max_retries) = "13";
    idx   download.download_checksum_idx = flip;
    bool  download.download_auto_detect_sha256 => direct (download.auto_detect_sha256) = flip;
    str   download.download_user_agent => direct (download.default_user_agent) = "sentinel-user-agent";

    // ── 外观 / 启动 ──
    idx   appearance.appearance_color_mode_idx = flip;
    idx   appearance.appearance_theme_color_idx = flip;
    idx   appearance.appearance_background_opacity_idx = flip;
    idx   appearance.appearance_language_idx = flip;
    idx   appearance.appearance_close_behavior_idx = flip;
    bool  appearance.appearance_show_detail_info => direct (appearance.show_detail_info) = flip;
    bool  appearance.appearance_compact_view => direct (appearance.compact_view) = flip;
    display appearance.appearance_column_file = ();
    bool  appearance.appearance_column_size = flip;
    bool  appearance.appearance_column_downloaded = flip;
    bool  appearance.appearance_column_status = flip;
    bool  appearance.appearance_column_progress = flip;
    bool  appearance.appearance_column_speed = flip;
    bool  appearance.appearance_column_priority = flip;
    bool  appearance.appearance_column_upload_speed = flip;
    bool  appearance.appearance_column_seeds = flip;
    bool  appearance.appearance_column_eta = flip;
    bool  appearance.autostart => direct (autostart) = flip;
    bool  appearance.prevent_sleep => direct (power.prevent_sleep) = flip;
    bool  appearance.notifications_enabled => direct (notifications.enabled) = flip;
    idx   appearance.double_click_completed_idx = flip;
    idx   appearance.double_click_uncompleted_idx = flip;
    usize appearance.max_in_memory_downloads (MaxInMemoryDownloads) => pos_clamp[10, 10000] (max_in_memory_downloads) = "50";

    // ── 代理 ──
    idx   proxy.proxy_mode_idx = flip;
    str   proxy.proxy_manual_url => direct (proxy.manual_url) = "http://127.0.0.1:7890";

    // ── 调度 ──
    idx   scheduler.scheduler_mode_idx = flip;
    usize scheduler.scheduler_max_parallel_threads (SchedulerMaxParallelThreads) => pos_max[128] (scheduler.automatic.max_parallel_threads) = "13";
    usize scheduler.scheduler_max_threads_per_task (SchedulerMaxThreadsPerTask) => pos_max[64] (scheduler.automatic.max_threads_per_task) = "13";
    usize scheduler.scheduler_min_threads_per_task (SchedulerMinThreadsPerTask) = "13";
    u64   scheduler.scheduler_downstream_bandwidth_mbps (SchedulerDownstreamBandwidthMbps) => mbps (scheduler.automatic.downstream_bandwidth_bps) = "13";
    idx   scheduler.scheduler_adaptive_profile_idx = flip;
    idx   scheduler.scheduler_chunk_strategy_idx = flip;
    bool  scheduler.scheduler_tail_sprint => direct (scheduler.tail_sprint_enabled) = flip;
    bool  scheduler.scheduler_connection_warmup => direct (scheduler.connection_warmup_enabled) = flip;
    bool  scheduler.scheduler_expert_mode => direct (scheduler.expert_mode) = flip;
    display scheduler.scheduler_expert_preset_idx = ();
    u64   scheduler.scheduler_tick_ms (SchedulerTickMs) => direct (scheduler.expert.scheduler_tick_ms) = "13";
    usize scheduler.scheduler_max_connections_per_host (SchedulerMaxConnectionsPerHost) => direct (scheduler.expert.max_connections_per_host) = "13";
    idx   scheduler.scheduler_queue_sort_strategy_idx = flip;
    f64   scheduler.scheduler_bbr_target_utilization (SchedulerBbrTargetUtilization) => f64_2dp (scheduler.expert.bbr_target_utilization) = "0.77";
    f64   scheduler.scheduler_pcc_utility_cost_per_thread (SchedulerPccUtilityCostPerThread) => f64_3dp (scheduler.expert.pcc_utility_cost_per_thread) = "0.045";
    u64   scheduler.scheduler_bbr_settling_secs (SchedulerBbrSettlingSecs) => direct (scheduler.expert.bbr_settling_secs) = "13";
    u64   scheduler.scheduler_bbr_cruise_reprobe_secs (SchedulerBbrCruiseReprobeSecs) => direct (scheduler.expert.bbr_cruise_reprobe_secs) = "13";
    u64   scheduler.scheduler_bbr_drain_stable_secs (SchedulerBbrDrainStableSecs) => direct (scheduler.expert.bbr_drain_stable_secs) = "13";
    u64   scheduler.scheduler_custom_chunk_size_mb (SchedulerCustomChunkSizeMb) => direct (scheduler.expert.custom_chunk_size_mb) = "13";
    u64   scheduler.scheduler_tail_sprint_stall_window_secs (SchedulerTailSprintStallWindowSecs) => direct (scheduler.expert.tail_sprint_stall_window_secs) = "13";
    u64   scheduler.scheduler_tail_sprint_min_split_size_mb (SchedulerTailSprintMinSplitSizeMb) => direct (scheduler.expert.tail_sprint_min_split_size_mb) = "13";
    u64   scheduler.scheduler_work_steal_min_split_size_mb (SchedulerWorkStealMinSplitSizeMb) => direct (scheduler.expert.work_steal_min_split_size_mb) = "13";
    u64   scheduler.scheduler_connect_timeout_secs (SchedulerConnectTimeoutSecs) => direct (scheduler.expert.connect_timeout_secs) = "13";
    u64   scheduler.scheduler_read_timeout_secs (SchedulerReadTimeoutSecs) => direct (scheduler.expert.read_timeout_secs) = "13";
    usize scheduler.scheduler_pool_max_idle_per_host (SchedulerPoolMaxIdlePerHost) => direct (scheduler.expert.pool_max_idle_per_host) = "13";
    u64   scheduler.scheduler_tcp_keepalive_secs (SchedulerTcpKeepaliveSecs) => direct (scheduler.expert.tcp_keepalive_secs) = "13";
    u64   scheduler.scheduler_retry_backoff_base_ms (SchedulerRetryBackoffBaseMs) => direct (scheduler.expert.retry_backoff_base_ms) = "13";
    u64   scheduler.scheduler_retry_backoff_max_ms (SchedulerRetryBackoffMaxMs) => direct (scheduler.expert.retry_backoff_max_ms) = "13";
    u64   scheduler.scheduler_retry_backoff_jitter_percent (SchedulerRetryBackoffJitterPercent) => direct (scheduler.expert.retry_backoff_jitter_percent) = "13";

    // ── BT 网络（基础 + 进阶 + 做种 + 反吸血） ──
    bool  bt.bt_lightweight_mode => direct (bt.lightweight_mode) = flip;
    bool  bt.dht_enabled => direct (bt.dht_enabled) = flip;
    u16   bt.listen_port (ListenPort) = "13";
    u32   bt.max_bt_connections (MaxPeersPerTorrent) => pos_max[4096] (bt.max_peers_per_torrent) = "13";
    u32   bt.bt_max_downloads (BtMaxDownloads) => pos_clamp[1, 1000] (bt.max_downloads) = "13";
    str   bt.tracker_url => direct (bt.tracker_list_url) = "http://tracker.invalid/announce";
    bool  bt.bt_upnp_enabled => direct (bt.upnp_enabled) = flip;
    bool  bt.bt_ipv6_enabled => direct (bt.enable_ipv6) = flip;
    bool  bt.bt_utp_enabled => direct (bt.enable_utp) = flip;
    u64   bt.bt_global_download_rate_limit_kb (BtGlobalDownloadRateLimit) => kib (bt.global_download_rate_limit) = "13";
    u64   bt.bt_global_upload_rate_limit_kb (BtGlobalUploadRateLimit) => kib (bt.global_upload_rate_limit) = "13";
    bool  bt.bt_pause_upload_when_limit => direct (bt.pause_upload_when_limit_reached) = flip;
    u64   bt.bt_upload_limit_kb (BtUploadLimit) => kib (bt.upload_limit_bytes) = "13";
    f64   bt.bt_upload_ratio_limit (BtUploadRatioLimit) => f64_nz_clamp[0.0, 1000.0] (bt.upload_ratio_limit) = "13";
    bool  bt.bt_anti_leech_enabled => direct (bt.anti_leech_enabled) = flip;
    idx   bt.bt_anti_leech_action_idx = flip;
    u64   bt.bt_anti_leech_grace_secs (BtAntiLeechGraceSecs) => direct (bt.anti_leech_grace_secs) = "13";
    f64   bt.bt_anti_leech_ratio (BtAntiLeechRatio) => f64_nz_clamp[0.0, 1.0] (bt.anti_leech_ratio) = "0.9";
    u64   bt.bt_anti_leech_ban_secs (BtAntiLeechBanSecs) => direct (bt.anti_leech_ban_secs) = "13";
    u32   bt.bt_anti_leech_max_upload_slots (BtAntiLeechMaxUploadSlots) => pos_clamp[1, 64] (bt.anti_leech_max_upload_slots) = "13";
    bool  bt.bt_blocklist_enabled => direct (bt.blocklist_enabled) = flip;
    str   bt.bt_blocklist_path => direct (bt.blocklist_path) = "sentinel-blocklist";

    // ── IO 基线与运行态只读展示 ──
    u64   io.io_buffer_limit_mb (IoBufferLimitMb) => clamp[64, 32768] (io_baseline.buffer_limit_mb) = "2001";
    u64   io.io_game_mode_buffer_mb (IoGameModeBufferMb) => clamp[16, 4096] (io_baseline.game_mode_buffer_mb) = "2001";
    u32   io.io_max_parallel_hdd (IoMaxParallelHdd) => clamp[1, 16] (io_baseline.max_parallel_hdd) = "13";
    u32   io.io_game_mode_max_parallel (IoGameModeMaxParallel) => clamp[1, 8] (io_baseline.game_mode_max_parallel) = "5";
    bool  io.io_hdd_buffer_enabled => direct (io_baseline.hdd_buffer_enabled) = flip;
    u64   io.io_ssd_write_combine_mb (IoSsdWriteCombineMb) => max[4096] (io_baseline.ssd_write_combine_mb) = "2001";
    display io.game_mode = ();
    display io.overclock_mode = ();
    display io.io_status_text = ();
    display io.disk_type_text = ();

    // ── 日志 ──
    bool  log.logging_enabled => direct (logging.enabled) = flip;
    idx   log.logging_level_idx = flip;
    str   log.logging_file_path => direct (logging.file_path) = "sentinel-log-path";
    u32   log.logging_retention_count (LoggingRetentionCount) => opt_max[10000] (logging.retention_count) = "13";
    u32   log.logging_retention_days (LoggingRetentionDays) => opt_max[36500] (logging.retention_days) = "13";

    // ── Aria2 RPC ──
    bool  aria2.aria2_enabled => direct (aria2_rpc.enabled) = flip;
    u16   aria2.aria2_port (Aria2Port) = "6801";
    str   aria2.aria2_secret => opt (aria2_rpc.secret) = "sentinel-secret";
    idx   aria2.aria2_auth_mode_idx = flip;

    // ── 关于 ──
    display about.app_version = ();
    display about.engine_version = ();
    display about.arch_info = ();
    display about.graphics_renderer = ();
}

#[cfg(test)]
#[path = "fields_tests.rs"]
mod tests;
