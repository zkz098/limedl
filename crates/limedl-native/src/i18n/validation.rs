//! Settings field labels and validation error messages.

use super::{Language, tr, tr_fmt};

/// Settings field referenced by a validation error message.
///
/// The label is localized so an English UI never surfaces Chinese text from
/// Rust-side validation (Slint `@tr` only covers strings inside `.slint` files).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SettingsField {
    MaxRetries,
    MaxParallelTasks,
    GlobalSpeedLimit,
    SchedulerMaxParallelThreads,
    SchedulerMaxThreadsPerTask,
    SchedulerMinThreadsPerTask,
    ListenPort,
    MaxPeersPerTorrent,
    BtMaxDownloads,
    BtGlobalDownloadRateLimit,
    BtGlobalUploadRateLimit,
    BtUploadLimit,
    BtUploadRatioLimit,
    BtAntiLeechGraceSecs,
    BtAntiLeechRatio,
    BtAntiLeechBanSecs,
    BtAntiLeechMaxUploadSlots,
    IoBufferLimitMb,
    IoGameModeBufferMb,
    IoMaxParallelHdd,
    IoGameModeMaxParallel,
    IoSsdWriteCombineMb,
    LoggingRetentionCount,
    LoggingRetentionDays,
    Aria2Port,
    MaxInMemoryDownloads,
    SpeedLimitStartHour,
    SpeedLimitEndHour,
    SpeedLimitLimit,
    DiskOverridePath,
    SchedulerTickMs,
    SchedulerMaxConnectionsPerHost,
    SchedulerAimdDegradeThreshold,
    SchedulerAimdIncreaseThreshold,
    SchedulerAimdSevereDropThreshold,
    SchedulerAimdCooldownSecs,
    SchedulerAimdSamplesNeeded,
    SchedulerAimdProbeStableCycles,
    SchedulerAimdDecreaseFactor,
    SchedulerAimdStepRatio,
    SchedulerAimdOscillationThreshold,
    SchedulerAimdHysteresisMultiplier,
    SchedulerCustomChunkSizeMb,
    SchedulerTailSprintStallWindowSecs,
    SchedulerTailSprintMinSplitSizeMb,
    SchedulerWorkStealMinSplitSizeMb,
    SchedulerConnectTimeoutSecs,
    SchedulerReadTimeoutSecs,
    SchedulerPoolMaxIdlePerHost,
    SchedulerTcpKeepaliveSecs,
    SchedulerRetryBackoffBaseMs,
    SchedulerRetryBackoffMaxMs,
    SchedulerRetryBackoffJitterPercent,
}

impl SettingsField {
    /// Localized field label used as the subject of a validation message.
    ///
    /// Each arm invokes `tr("...", lang)` directly with a string literal so
    /// static catalog scanners (`cargo warden i18n check` with
    /// `check_unused = true`) see every key as referenced.
    pub fn label(self, lang: Language) -> &'static str {
        use SettingsField as F;
        match self {
            F::MaxRetries => tr("Max retries", lang),
            F::MaxParallelTasks => tr("Max parallel tasks", lang),
            F::GlobalSpeedLimit => tr("Global speed limit", lang),
            F::SchedulerMaxParallelThreads => tr("Scheduler max parallel threads", lang),
            F::SchedulerMaxThreadsPerTask => tr("Max threads per task", lang),
            F::SchedulerMinThreadsPerTask => tr("Min threads per task", lang),
            F::ListenPort => tr("BT listen port", lang),
            F::MaxPeersPerTorrent => tr("Max peers per torrent", lang),
            F::BtMaxDownloads => tr("BT max downloads", lang),
            F::BtGlobalDownloadRateLimit => tr("BT global download limit", lang),
            F::BtGlobalUploadRateLimit => tr("BT global upload limit", lang),
            F::BtUploadLimit => tr("Seeding upload limit", lang),
            F::BtUploadRatioLimit => tr("Share ratio limit", lang),
            F::BtAntiLeechGraceSecs => tr("Anti-leech grace period", lang),
            F::BtAntiLeechRatio => tr("Anti-leech ratio threshold", lang),
            F::BtAntiLeechBanSecs => tr("Anti-leech ban duration", lang),
            F::BtAntiLeechMaxUploadSlots => tr("Anti-leech upload slots", lang),
            F::IoBufferLimitMb => tr("IO buffer limit", lang),
            F::IoGameModeBufferMb => tr("Game mode buffer", lang),
            F::IoMaxParallelHdd => tr("Max parallel HDD transfers", lang),
            F::IoGameModeMaxParallel => tr("Game mode max parallel", lang),
            F::IoSsdWriteCombineMb => tr("SSD write-combine buffer", lang),
            F::LoggingRetentionCount => tr("Log retention count", lang),
            F::LoggingRetentionDays => tr("Log retention days", lang),
            F::Aria2Port => tr("Aria2 port", lang),
            F::MaxInMemoryDownloads => tr("In-memory record limit", lang),
            F::SpeedLimitStartHour => tr("Speed limit schedule start hour", lang),
            F::SpeedLimitEndHour => tr("Speed limit schedule end hour", lang),
            F::SpeedLimitLimit => tr("Speed limit schedule rate", lang),
            F::DiskOverridePath => tr("Media override directory", lang),
            F::SchedulerTickMs => tr("Scheduler tick duration", lang),
            F::SchedulerMaxConnectionsPerHost => tr("Max connections per host", lang),
            F::SchedulerAimdDegradeThreshold => tr("AIMD degrade threshold", lang),
            F::SchedulerAimdIncreaseThreshold => tr("AIMD increase threshold", lang),
            F::SchedulerAimdSevereDropThreshold => tr("AIMD severe drop threshold", lang),
            F::SchedulerAimdCooldownSecs => tr("AIMD cooldown duration", lang),
            F::SchedulerAimdSamplesNeeded => tr("AIMD samples needed", lang),
            F::SchedulerAimdProbeStableCycles => tr("AIMD probe stable cycles", lang),
            F::SchedulerAimdDecreaseFactor => tr("AIMD decrease factor", lang),
            F::SchedulerAimdStepRatio => tr("AIMD additive step ratio", lang),
            F::SchedulerAimdOscillationThreshold => tr("AIMD oscillation threshold", lang),
            F::SchedulerAimdHysteresisMultiplier => tr("AIMD hysteresis multiplier", lang),
            F::SchedulerCustomChunkSizeMb => tr("Custom chunk size", lang),
            F::SchedulerTailSprintStallWindowSecs => tr("Tail sprint stall window", lang),
            F::SchedulerTailSprintMinSplitSizeMb => tr("Tail sprint min split size", lang),
            F::SchedulerWorkStealMinSplitSizeMb => tr("Work steal min split size", lang),
            F::SchedulerConnectTimeoutSecs => tr("Network connect timeout", lang),
            F::SchedulerReadTimeoutSecs => tr("Network read timeout", lang),
            F::SchedulerPoolMaxIdlePerHost => tr("Connection pool max idle per host", lang),
            F::SchedulerTcpKeepaliveSecs => tr("TCP keepalive duration", lang),
            F::SchedulerRetryBackoffBaseMs => tr("Retry backoff base delay", lang),
            F::SchedulerRetryBackoffMaxMs => tr("Retry backoff max delay", lang),
            F::SchedulerRetryBackoffJitterPercent => tr("Retry backoff jitter percent", lang),
        }
    }
}

/// "expected a number" validation error for `field`.
pub fn format_validation_number(lang: Language, field: SettingsField, value: &str) -> String {
    tr_fmt(
        "Invalid {}: '{}' — please enter a valid number",
        lang,
        &[&field.label(lang), &value],
    )
}

/// "expected an integer" validation error for `field`.
pub fn format_validation_integer(lang: Language, field: SettingsField, value: &str) -> String {
    tr_fmt(
        "Invalid {}: '{}' — please enter a valid integer",
        lang,
        &[&field.label(lang), &value],
    )
}

/// "expected a TCP port" validation error for `field`.
pub fn format_validation_port(lang: Language, field: SettingsField, value: &str) -> String {
    tr_fmt(
        "Invalid {}: '{}' — please enter a port in 0-65535",
        lang,
        &[&field.label(lang), &value],
    )
}

/// "value out of range" validation error for `field`.
pub fn format_validation_range(lang: Language, field: SettingsField, min: u32, max: u32) -> String {
    tr_fmt(
        "{} must be between {} and {}",
        lang,
        &[&field.label(lang), &min, &max],
    )
}

/// Port 0 is rejected because it would let the OS pick an unpredictable port.
pub fn format_validation_port_zero(lang: Language, field: SettingsField) -> String {
    tr_fmt("{} cannot be 0", lang, &[&field.label(lang)])
}

/// Manual proxy mode requires a proxy URL.
pub fn format_proxy_url_required(lang: Language) -> String {
    tr(
        "A proxy URL is required when the proxy mode is manual",
        lang,
    )
    .to_string()
}

/// "expected an absolute path" validation error for `field`.
///
/// A relative key can never match a download destination — the engine's lookup
/// compares normalized absolute paths — and Windows detection silently answers
/// "SSD" for one, so the editor must not persist it.
pub fn format_validation_absolute_path(
    lang: Language,
    field: SettingsField,
    value: &str,
) -> String {
    tr_fmt(
        "{} must be an absolute path: '{}' (e.g. D:\\Downloads or \\\\NAS\\share)",
        lang,
        &[&field.label(lang), &value],
    )
}

/// Two rows of a list editor point at the same path.
pub fn format_validation_duplicate_path(lang: Language, value: &str) -> String {
    tr_fmt(
        "Duplicate path: '{}' — one entry per directory",
        lang,
        &[&value],
    )
}

/// Invalid IP literal typed into the CDN manual override field.
pub fn format_invalid_ip(lang: Language) -> &'static str {
    tr("Invalid IP address format", lang)
}

/// A per-client Aria2 token row was left without a name.
pub fn format_validation_client_name_empty(lang: Language) -> String {
    tr("Client name cannot be empty", lang).to_string()
}

/// Two per-client Aria2 rows share a name.
pub fn format_validation_client_name_duplicate(lang: Language, name: &str) -> String {
    tr_fmt("Duplicate client name: '{}'", lang, &[&name])
}

/// A per-client Aria2 row has no token (its generation failed or it was
/// hand-edited).
pub fn format_validation_client_token_missing(lang: Language, name: &str) -> String {
    tr_fmt("Client '{}' has no token — regenerate it", lang, &[&name])
}

/// Default label for a freshly added Aria2 client row.
pub fn format_aria2_client_default_name(index: usize, lang: Language) -> String {
    tr_fmt("Client {}", lang, &[&index])
}
