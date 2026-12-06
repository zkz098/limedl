//! Single source of truth for the `SettingsFormData` fields.
//!
//! Every field of the Slint-generated `SettingsFormData` appears exactly once in
//! the `settings_form_fields!` table below. The table is what keeps the three
//! hand-written settings paths (`to_form.rs`, `from_form.rs` and
//! `limedl-rpc`'s `options.rs`) from silently drifting apart when a field is
//! added:
//!
//! * `FormFields::validate` derives the numeric validation of the text fields
//!   (parse type + localized message function) from the `uNN`/`f64` rows, so the
//!   five near-identical `check_*` closures that used to live in `from_form.rs`
//!   no longer have to be kept in sync by hand.
//! * The test-only helpers (`FormFields::sentinel_form`, `FormFields::changed`,
//!   `FormFields::names`) drive the completeness test
//!   in this module, which fails when a field is dropped from either direction of
//!   the conversion or when a new `AppSettings` leaf is not wired to the form.
//!
//! Rows are tagged by kind:
//!
//! * `str` — text field, no validation;
//! * `bool` — checkbox;
//! * `idx` — ComboBox index into one of the `combo.rs` lists;
//! * `u16` / `u32` / `usize` / `u64` / `f64` — numeric text field; the parenthesised
//!   identifier is the [`crate::i18n::SettingsField`] label used in the message;
//! * `display` — a field that is *not* part of the form↔settings round-trip: it
//!   is a runtime display value (`game_mode`, `app_version`, …), a UI-only
//!   convenience (the expert-preset picker), or a value the conversion derives
//!   instead of reading (the always-on `file` column). It is still listed here so
//!   the field-name completeness test covers it.
//!
//! The sentinel is the value the completeness test writes into the form. For
//! `bool`/`idx` rows it is `flip`, meaning the test writes the opposite of the
//! rendered default so it does not have to know each field's default; the other
//! kinds carry a bare string literal (wrapped into a `SharedString` by the
//! macro) chosen to survive the clamps in `from_form.rs` and to differ from the
//! default.

#[cfg(test)]
use slint::SharedString;

use crate::SettingsFormData;
use crate::i18n::{self, Language};

/// Parse a trimmed text field, skipping empty input.
///
/// `message` is the localized formatter for the field's numeric class, so the
/// error text stays identical to the hand-written version this replaced.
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

/// The other end of a ComboBox list, so a sentinel index is always a valid one
/// and always differs from the default.
#[cfg(test)]
fn flip_combo_index(index: i32) -> i32 {
    if index == 0 { 1 } else { 0 }
}

/// Declares the field table once and generates the accessors built on it.
macro_rules! settings_form_fields {
    ($( $kind:ident $group:ident . $field:ident $(($label:ident))? = $sentinel:tt ; )+) => {
        /// Field-table accessors; see the module documentation.
        pub(crate) struct FormFields;

        impl FormFields {
            /// Validate every numeric text field, skipping empty input.
            ///
            /// Replaces the per-field `check_*(...)` calls that used to sit in
            /// `from_form::validate_form`; the kinds and messages are unchanged.
            pub(crate) fn validate(
                form: &SettingsFormData,
                lang: Language,
            ) -> Result<(), String> {
                $(
                    settings_form_fields!(@validate form, lang, $kind $group . $field $(($label))?);
                )+
                Ok(())
            }

            /// Every `group.field` path, in table order.
            #[cfg(test)]
            pub(crate) fn names() -> &'static [&'static str] {
                &[ $( concat!(stringify!($group), ".", stringify!($field)), )+ ]
            }

            /// A form whose round-trip fields all hold their sentinel value.
            /// The `display` rows are left at `Default::default()`.
            #[cfg(test)]
            pub(crate) fn sentinel_form(base: &SettingsFormData) -> SettingsFormData {
                let mut form = SettingsFormData::default();
                $(
                    settings_form_fields!(@sent form, base, $kind $group . $field, $sentinel);
                )+
                form
            }

            /// Paths of the round-trip fields whose value differs between the
            /// two forms.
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

    // ── @validate: one arm per numeric kind; everything else validates nothing ──
    (@validate $form:ident, $lang:ident, u16 $group:ident . $field:ident ($label:ident)) => {
        check_parse::<u16>(
            $form.$group.$field.trim(),
            $lang,
            i18n::SettingsField::$label,
            i18n::format_validation_port,
        )?;
    };
    (@validate $form:ident, $lang:ident, u32 $group:ident . $field:ident ($label:ident)) => {
        check_parse::<u32>(
            $form.$group.$field.trim(),
            $lang,
            i18n::SettingsField::$label,
            i18n::format_validation_integer,
        )?;
    };
    (@validate $form:ident, $lang:ident, usize $group:ident . $field:ident ($label:ident)) => {
        check_parse::<usize>(
            $form.$group.$field.trim(),
            $lang,
            i18n::SettingsField::$label,
            i18n::format_validation_integer,
        )?;
    };
    (@validate $form:ident, $lang:ident, u64 $group:ident . $field:ident ($label:ident)) => {
        check_parse::<u64>(
            $form.$group.$field.trim(),
            $lang,
            i18n::SettingsField::$label,
            i18n::format_validation_number,
        )?;
    };
    (@validate $form:ident, $lang:ident, f64 $group:ident . $field:ident ($label:ident)) => {
        check_parse::<f64>(
            $form.$group.$field.trim(),
            $lang,
            i18n::SettingsField::$label,
            i18n::format_validation_number,
        )?;
    };
    (@validate $form:ident, $lang:ident, $kind:ident $group:ident . $field:ident) => {};

    // ── @sent: write the sentinel, skipping runtime/derived rows ──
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

    // ── @diff: compare the round-tripped fields ──
    (@diff $changed:ident, $base:ident, $other:ident, display $group:ident . $field:ident) => {};
    (@diff $changed:ident, $base:ident, $other:ident, $kind:ident $group:ident . $field:ident) => {
        if $base.$group.$field != $other.$group.$field {
            $changed.push(concat!(stringify!($group), ".", stringify!($field)));
        }
    };
}

settings_form_fields! {
    // ── 常规下载 ──
    str   download.default_download_dir = "sentinel-download-dir";
    usize download.max_parallel_tasks (MaxParallelTasks) = "13";
    u64   download.global_speed_limit_kb (GlobalSpeedLimit) = "13";
    u32   download.download_max_retries (MaxRetries) = "13";
    idx   download.download_checksum_idx = flip;
    bool  download.download_auto_detect_sha256 = flip;
    str   download.download_user_agent = "sentinel-user-agent";

    // ── 外观 / 启动 ──
    idx   appearance.appearance_color_mode_idx = flip;
    idx   appearance.appearance_theme_color_idx = flip;
    idx   appearance.appearance_background_opacity_idx = flip;
    idx   appearance.appearance_language_idx = flip;
    idx   appearance.appearance_close_behavior_idx = flip;
    bool  appearance.appearance_show_detail_info = flip;
    bool  appearance.appearance_compact_view = flip;
    // The file column is forced on by `from_form` (an all-false selection would
    // hide the task name), so it cannot round-trip; `visible_columns` as a whole
    // is still covered by the other nine columns.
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
    bool  appearance.autostart = flip;
    bool  appearance.prevent_sleep = flip;
    bool  appearance.notifications_enabled = flip;
    idx   appearance.double_click_completed_idx = flip;
    idx   appearance.double_click_uncompleted_idx = flip;
    usize appearance.max_in_memory_downloads (MaxInMemoryDownloads) = "50";

    // ── 代理 ──
    idx   proxy.proxy_mode_idx = flip;
    str   proxy.proxy_manual_url = "http://127.0.0.1:7890";

    // ── 调度 ──
    idx   scheduler.scheduler_mode_idx = flip;
    usize scheduler.scheduler_max_parallel_threads (SchedulerMaxParallelThreads) = "13";
    usize scheduler.scheduler_max_threads_per_task (SchedulerMaxThreadsPerTask) = "13";
    usize scheduler.scheduler_min_threads_per_task (SchedulerMinThreadsPerTask) = "13";
    idx   scheduler.scheduler_adaptive_profile_idx = flip;
    idx   scheduler.scheduler_chunk_strategy_idx = flip;
    bool  scheduler.scheduler_tail_sprint = flip;
    bool  scheduler.scheduler_connection_warmup = flip;
    bool  scheduler.scheduler_expert_mode = flip;
    // Derived from the expert values by `to_form` and written by the dialog's
    // preset buttons, never by `from_form`: a display-only convenience.
    display scheduler.scheduler_expert_preset_idx = ();
    u64   scheduler.scheduler_tick_ms (SchedulerTickMs) = "13";
    usize scheduler.scheduler_max_connections_per_host (SchedulerMaxConnectionsPerHost) = "13";
    idx   scheduler.scheduler_queue_sort_strategy_idx = flip;
    f64   scheduler.scheduler_aimd_degrade_threshold (SchedulerAimdDegradeThreshold) = "0.31";
    f64   scheduler.scheduler_aimd_increase_threshold (SchedulerAimdIncreaseThreshold) = "0.31";
    f64   scheduler.scheduler_aimd_severe_drop_threshold (SchedulerAimdSevereDropThreshold) = "0.31";
    u64   scheduler.scheduler_aimd_cooldown_secs (SchedulerAimdCooldownSecs) = "13";
    u32   scheduler.scheduler_aimd_samples_needed (SchedulerAimdSamplesNeeded) = "13";
    u32   scheduler.scheduler_aimd_probe_stable_cycles (SchedulerAimdProbeStableCycles) = "13";
    f64   scheduler.scheduler_aimd_decrease_factor (SchedulerAimdDecreaseFactor) = "0.31";
    f64   scheduler.scheduler_aimd_step_ratio (SchedulerAimdStepRatio) = "0.31";
    u32   scheduler.scheduler_aimd_oscillation_threshold (SchedulerAimdOscillationThreshold) = "13";
    u32   scheduler.scheduler_aimd_hysteresis_multiplier (SchedulerAimdHysteresisMultiplier) = "13";
    u64   scheduler.scheduler_custom_chunk_size_mb (SchedulerCustomChunkSizeMb) = "13";
    u64   scheduler.scheduler_tail_sprint_stall_window_secs (SchedulerTailSprintStallWindowSecs) = "13";
    u64   scheduler.scheduler_tail_sprint_min_split_size_mb (SchedulerTailSprintMinSplitSizeMb) = "13";
    u64   scheduler.scheduler_work_steal_min_split_size_mb (SchedulerWorkStealMinSplitSizeMb) = "13";
    u64   scheduler.scheduler_connect_timeout_secs (SchedulerConnectTimeoutSecs) = "13";
    u64   scheduler.scheduler_read_timeout_secs (SchedulerReadTimeoutSecs) = "13";
    usize scheduler.scheduler_pool_max_idle_per_host (SchedulerPoolMaxIdlePerHost) = "13";
    u64   scheduler.scheduler_tcp_keepalive_secs (SchedulerTcpKeepaliveSecs) = "13";
    u64   scheduler.scheduler_retry_backoff_base_ms (SchedulerRetryBackoffBaseMs) = "13";
    u64   scheduler.scheduler_retry_backoff_max_ms (SchedulerRetryBackoffMaxMs) = "13";
    u64   scheduler.scheduler_retry_backoff_jitter_percent (SchedulerRetryBackoffJitterPercent) = "13";

    // ── BT 网络（基础 + 进阶） ──
    bool  bt.bt_lightweight_mode = flip;
    bool  bt.dht_enabled = flip;
    u16   bt.listen_port (ListenPort) = "13";
    u32   bt.max_bt_connections (MaxPeersPerTorrent) = "13";
    u32   bt.bt_max_downloads (BtMaxDownloads) = "13";
    str   bt.tracker_url = "http://tracker.invalid/announce";
    bool  bt.bt_upnp_enabled = flip;
    bool  bt.bt_ipv6_enabled = flip;
    bool  bt.bt_utp_enabled = flip;
    u64   bt.bt_global_download_rate_limit_kb (BtGlobalDownloadRateLimit) = "13";
    u64   bt.bt_global_upload_rate_limit_kb (BtGlobalUploadRateLimit) = "13";

    // ── BT 做种与反吸血 ──
    bool  bt.bt_pause_upload_when_limit = flip;
    u64   bt.bt_upload_limit_kb (BtUploadLimit) = "13";
    f64   bt.bt_upload_ratio_limit (BtUploadRatioLimit) = "13";
    bool  bt.bt_anti_leech_enabled = flip;
    idx   bt.bt_anti_leech_action_idx = flip;
    u64   bt.bt_anti_leech_grace_secs (BtAntiLeechGraceSecs) = "13";
    // Clamped to 0.0..=1.0 by `from_form`.
    f64   bt.bt_anti_leech_ratio (BtAntiLeechRatio) = "0.9";
    u64   bt.bt_anti_leech_ban_secs (BtAntiLeechBanSecs) = "13";
    u32   bt.bt_anti_leech_max_upload_slots (BtAntiLeechMaxUploadSlots) = "13";
    bool  bt.bt_blocklist_enabled = flip;
    str   bt.bt_blocklist_path = "sentinel-blocklist";

    // ── IO 基线 ──
    u64   io.io_buffer_limit_mb (IoBufferLimitMb) = "2001";
    u64   io.io_game_mode_buffer_mb (IoGameModeBufferMb) = "2001";
    u32   io.io_max_parallel_hdd (IoMaxParallelHdd) = "13";
    u32   io.io_game_mode_max_parallel (IoGameModeMaxParallel) = "5";
    bool  io.io_hdd_buffer_enabled = flip;
    u64   io.io_ssd_write_combine_mb (IoSsdWriteCombineMb) = "2001";
    // ── 运行态只读展示（由 `to_form` 的入参填充，不落盘） ──
    display io.game_mode = ();
    display io.overclock_mode = ();
    display io.io_status_text = ();
    display io.disk_type_text = ();

    // ── 日志 ──
    bool  log.logging_enabled = flip;
    idx   log.logging_level_idx = flip;
    str   log.logging_file_path = "sentinel-log-path";
    u32   log.logging_retention_count (LoggingRetentionCount) = "13";
    u32   log.logging_retention_days (LoggingRetentionDays) = "13";

    // ── Aria2 RPC ──
    bool  aria2.aria2_enabled = flip;
    u16   aria2.aria2_port (Aria2Port) = "6801";
    str   aria2.aria2_secret = "sentinel-secret";
    idx   aria2.aria2_auth_mode_idx = flip;

    // ── 关于 ──
    display about.app_version = ();
    display about.engine_version = ();
    display about.arch_info = ();
    display about.graphics_renderer = ();
}

#[cfg(test)]
mod tests {
    use std::collections::{BTreeMap, HashMap};
    use std::path::{Path, PathBuf};

    use limedl_types::types::AppSettings;

    use super::*;
    use crate::bridge::{app_settings_to_form, update_app_settings_from_form};

    /// Settings leaves that are intentionally not edited from the settings
    /// dialog, with the reason. Each entry is a deliberate statement, which is
    /// the point of the list: a new leaf that lands here silently is exactly
    /// what this test exists to prevent.
    const NOT_ON_THE_FORM: &[&str] = &[
        // Written by the setup wizard, not the settings dialog.
        "setupCompleted",
        "lastSetupStep",
        // Written by the table header (see `ui_sync::apply_sort`), which
        // persists the sort order so it survives a restart.
        "appearance.sortKey",
        "appearance.sortDirection",
        // Engine-only knobs: they have no dialog control in the desktop client
        // and are set through the settings file / the server CLI.
        "scheduler.http3AltSvcEnabled",
        "aria2Rpc.listenAddress",
        "aria2Rpc.corsAllowedOrigins",
        "aria2Rpc.allowAnyOrigin",
        "aria2Rpc.exitOnShutdown",
        // Engine-managed state, not a user preference.
        "bt.trackerList",
        // Edited by their own dialogs: the Labs dialog (CDN + URL rewrite),
        // the Aria2 client list and the speed-limit schedule.
        "speedLimitSchedule",
        "urlRewrite.enabled",
        "urlRewrite.rules",
        "aria2Rpc.clients",
        "cdnAcceleration.enabled",
        "cdnAcceleration.provider",
        "cdnAcceleration.customTestUrl",
        "cdnAcceleration.customCidrs",
        "cdnAcceleration.activeIp",
        "cdnAcceleration.activeSpeedMbps",
        "cdnAcceleration.lastTestAtMs",
        "cdnAcceleration.lastError",
    ];

    fn struct_fields(source: &str, struct_name: &str) -> Vec<(String, String)> {
        let needle = format!("export struct {struct_name}");
        let start = source
            .find(&needle)
            .unwrap_or_else(|| panic!("{needle} declaration in ui/types.slint"));
        let after_brace = &source[start..];
        let body = &after_brace[after_brace.find('{').expect("struct body") + 1..];
        let body = &body[..body.find("\n}").expect("struct end")];

        body.lines()
            .filter_map(|line| {
                let line = line.split("//").next().unwrap_or("").trim();
                if line.is_empty() {
                    return None;
                }
                let (name, rest) = line.split_once(':')?;
                let ty = rest.trim().trim_end_matches(',').trim();
                Some((name.trim().to_string(), ty.to_string()))
            })
            .collect()
    }

    /// `group.field` paths declared across the per-tab sub-structs referenced
    /// by `export struct SettingsFormData` in `ui/types.slint`.
    fn declared_form_fields() -> Vec<String> {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("ui/types.slint");
        let source = std::fs::read_to_string(&path).expect("read ui/types.slint");
        let mut out = Vec::new();
        for (group, ty) in struct_fields(&source, "SettingsFormData") {
            for (field, _) in struct_fields(&source, &ty) {
                out.push(format!("{group}.{field}"));
            }
        }
        out
    }

    /// Flatten a settings value into `dotted.path -> rendered value`, treating
    /// arrays as a single leaf (the form edits them as one row list).
    fn json_leaves(value: &serde_json::Value) -> BTreeMap<String, String> {
        fn walk(value: &serde_json::Value, prefix: &str, out: &mut BTreeMap<String, String>) {
            match value {
                serde_json::Value::Object(map) => {
                    for (key, child) in map {
                        let path = if prefix.is_empty() {
                            key.clone()
                        } else {
                            format!("{prefix}.{key}")
                        };
                        walk(child, &path, out);
                    }
                }
                other => {
                    out.insert(prefix.to_string(), other.to_string());
                }
            }
        }

        let mut out = BTreeMap::new();
        walk(value, "", &mut out);
        out
    }

    /// Every field of `SettingsFormData` is declared in the table, and vice
    /// versa: a field added to `ui/types.slint` without a table row fails here.
    #[test]
    fn table_covers_every_settings_form_field() {
        let mut declared = declared_form_fields();
        declared.sort();

        let mut table: Vec<String> = FormFields::names()
            .iter()
            .map(|n| (*n).to_string())
            .collect();
        table.sort();

        let missing: Vec<&String> = declared.iter().filter(|f| !table.contains(f)).collect();
        let stale: Vec<&String> = table.iter().filter(|f| !declared.contains(f)).collect();
        assert!(
            missing.is_empty() && stale.is_empty(),
            "ui/types.slint and forms/fields.rs disagree:\n\
             missing from the table: {missing:?}\n\
             not in ui/types.slint: {stale:?}"
        );
    }

    /// The completeness test: a sentinel form is pushed through
    /// `from_form` and back through `to_form`, and every field and every
    /// `AppSettings` leaf has to move.
    ///
    /// Both assertions are difference-based rather than equality-based on
    /// purpose: the conversion clamps and reformats values (kib conversion,
    /// `{:.2}` floats, forced-on columns), so requiring exact round-trip
    /// equality would make the test a second copy of those rules. Requiring
    /// *movement* is enough to catch the bug class this guards: a field that is
    /// added to one side and forgotten on the other.
    #[test]
    fn every_settings_leaf_round_trips_through_the_form() {
        let lang = Language::EnUs;
        let base_settings = AppSettings::default();
        let base_form = app_settings_to_form(&base_settings, false, false, "", "", lang);
        let sentinel = FormFields::sentinel_form(&base_form);

        let mut applied = AppSettings::default();
        update_app_settings_from_form(&mut applied, &sentinel, lang)
            .expect("the sentinel form must pass validation");

        // Direction 1: `to_form` has to render exactly what `from_form` wrote.
        // Exact equality rather than "the field moved": the sentinels are chosen
        // to survive the clamps and the rounding, so a clamp that silently
        // swallows a value (or a `{:.2}`-style reformat that drifts) fails here
        // too. Only the `display` rows are excluded, and only `appearance_column_file`
        // is forced by either direction (`from_form` always keeps the file column).
        let rendered = app_settings_to_form(&applied, false, false, "", "", lang);
        let lossy = FormFields::changed(&sentinel, &rendered);
        assert!(
            lossy.is_empty(),
            "fields that do not round-trip exactly through `from_form` + `to_form`\n\
             (widen the sentinel, or the conversion is lossy): {lossy:#?}"
        );

        // Direction 2: `from_form` has to write every settings leaf.
        let base_leaves = json_leaves(&serde_json::to_value(&base_settings).expect("serialize"));
        let applied_leaves = json_leaves(&serde_json::to_value(&applied).expect("serialize"));
        let unchanged: Vec<&String> = base_leaves
            .iter()
            .filter(|(path, value)| {
                !NOT_ON_THE_FORM.contains(&path.as_str())
                    && applied_leaves.get(*path) == Some(value)
            })
            .map(|(path, _)| path)
            .collect();
        assert!(
            unchanged.is_empty(),
            "`AppSettings` leaves with no settings-dialog field, and not listed in\n\
             NOT_ON_THE_FORM: {unchanged:#?}"
        );
    }

    /// Convert a camelCase leaf path (`appearance.showDetailInfo`) into the
    /// snake_case Rust access path (`appearance.show_detail_info`).
    fn snake_path(path: &str) -> String {
        path.split('.')
            .map(|segment| {
                let mut out = String::new();
                for ch in segment.chars() {
                    if ch.is_ascii_uppercase() {
                        out.push('_');
                        out.push(ch.to_ascii_lowercase());
                    } else {
                        out.push(ch);
                    }
                }
                out
            })
            .collect::<Vec<_>>()
            .join(".")
    }

    fn skip_line_comment(chars: &[char], mut i: usize) -> usize {
        while i < chars.len() && chars[i] != '\n' {
            i += 1;
        }
        i
    }

    fn skip_block_comment(chars: &[char], mut i: usize) -> usize {
        i += 2;
        while i + 1 < chars.len() && !(chars[i] == '*' && chars[i + 1] == '/') {
            i += 1;
        }
        i + 2
    }

    fn skip_string_literal(chars: &[char], mut i: usize) -> usize {
        i += 1;
        while i < chars.len() {
            match chars[i] {
                '\\' => i += 2,
                '"' => return i + 1,
                _ => i += 1,
            }
        }
        i
    }

    /// Remove comments and string/char literal contents so a field name in a
    /// doc comment or a catalog string is not mistaken for a read.
    fn strip_comments_and_strings(text: &str) -> String {
        let chars: Vec<char> = text.chars().collect();
        let mut out = String::with_capacity(text.len());
        let mut i = 0;
        while i < chars.len() {
            let next = chars.get(i + 1).copied();
            match (chars[i], next) {
                ('/', Some('/')) => {
                    i = skip_line_comment(&chars, i);
                    out.push('\n');
                }
                ('/', Some('*')) => {
                    i = skip_block_comment(&chars, i);
                    out.push(' ');
                }
                ('\'', _) => {
                    i += if chars.get(i + 2) == Some(&'\'') {
                        3
                    } else {
                        1
                    };
                    out.push(' ');
                }
                ('"', _) => {
                    i = skip_string_literal(&chars, i);
                    out.push(' ');
                }
                (c, _) => {
                    out.push(c);
                    i += 1;
                }
            }
        }
        out
    }

    /// Remove `#[cfg(test)]` items so a test-only access does not count as a
    /// consumer of a production setting.
    fn strip_cfg_test_blocks(text: &str) -> String {
        let mut out = String::new();
        let mut rest = text;
        while let Some(pos) = rest.find("#[cfg(test)]") {
            out.push_str(&rest[..pos]);
            let after = &rest[pos + "#[cfg(test)]".len()..];
            let brace = after.find('{');
            let semi = after.find(';');
            let end = match (brace, semi) {
                (Some(b), Some(s)) if s < b => s + 1,
                (Some(b), _) => {
                    let mut depth = 0usize;
                    let mut end = after.len();
                    for (idx, ch) in after[b..].char_indices() {
                        match ch {
                            '{' => depth += 1,
                            '}' => {
                                depth -= 1;
                                if depth == 0 {
                                    end = b + idx + 1;
                                    break;
                                }
                            }
                            _ => {}
                        }
                    }
                    end
                }
                (None, Some(s)) => s + 1,
                (None, None) => after.len(),
            };
            rest = &after[end..];
        }
        out.push_str(rest);
        out
    }

    fn is_access_boundary(c: Option<char>) -> bool {
        c.is_none_or(|c| !(c.is_alphanumeric() || c == '_'))
    }

    fn has_access(text: &str, needle: &str) -> bool {
        text.match_indices(needle).any(|(index, _)| {
            let after = text[index + needle.len()..].chars().next();
            is_access_boundary(after)
        })
    }

    /// Recursively collect `.rs` files below `dir`.
    fn collect_rs_files(dir: &Path, list: &mut Vec<PathBuf>) {
        if let Ok(entries) = std::fs::read_dir(dir) {
            for entry in entries.flatten() {
                let path = entry.path();
                if path.is_dir() {
                    collect_rs_files(&path, list);
                } else if path.extension().is_some_and(|ext| ext == "rs") {
                    list.push(path);
                }
            }
        }
    }

    /// A settings leaf with no reader anywhere is dead config: it is serialized,
    /// migrated and displayed by nothing (the class `showHeatmap` belonged to).
    ///
    /// Leaves are enumerated from serde, so a new field cannot be forgotten.
    /// The scan excludes the definition/defaults, tests, this table, comments
    /// and strings, and requires a Rust field access somewhere in the workspace.
    /// On-form preferences are satisfied by their `to_form`/`from_form`
    /// mapping; an off-form leaf needs a consumer of its own. Duplicate leaf
    /// names (`enabled`, `mode`) are matched on their parent-qualified path so a
    /// live field cannot vouch for a dead namesake.
    #[test]
    fn every_settings_leaf_has_a_consumer() {
        let base_dir = Path::new(env!("CARGO_MANIFEST_DIR"));
        let workspace = base_dir.join("../..");
        let mut files = Vec::new();
        collect_rs_files(&workspace.join("crates"), &mut files);

        let sources: Vec<String> = files
            .iter()
            .filter(|path| {
                let rel = path.to_string_lossy().replace('\\', "/");
                !rel.ends_with("types/settings.rs")
                    && !rel.contains("/tests/")
                    && !rel.contains("/ui_tests/")
                    && !rel.ends_with("tests.rs")
                    && !rel.ends_with("_tests.rs")
                    && !rel.ends_with("bridge/forms/fields.rs")
                    && !rel.ends_with("i18n/catalog.rs")
            })
            .map(|path| {
                let text = std::fs::read_to_string(path).expect("read rust source");
                strip_comments_and_strings(&strip_cfg_test_blocks(&text))
            })
            .collect();

        let leaves = json_leaves(&serde_json::to_value(AppSettings::default()).expect("serialize"));
        let mut counts: HashMap<&str, usize> = HashMap::new();
        for path in leaves.keys() {
            let field = path.rsplit('.').next().unwrap_or(path);
            *counts.entry(field).or_default() += 1;
        }

        let mut dead = Vec::new();
        for path in leaves.keys() {
            let field = path.rsplit('.').next().unwrap_or(path);
            let snake_field = snake_path(field);
            let snake = snake_path(path);
            let needle = if counts.get(field).copied().unwrap_or(0) > 1 {
                snake
            } else {
                format!(".{snake_field}")
            };
            if !sources.iter().any(|text| has_access(text, &needle)) {
                dead.push(path.clone());
            }
        }

        dead.sort();
        assert!(
            dead.is_empty(),
            "settings leaves that no code reads outside the settings form (wire them up or \
             remove them): {dead:#?}"
        );
    }
}
