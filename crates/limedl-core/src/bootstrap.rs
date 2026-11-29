//! Shared subsystem initialization used by both the desktop client and NAS server.
//! Single canonical initialization sequence — add new subsystems here once.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use crate::backend_registry::BackendRegistry;
#[cfg(feature = "bt")]
use crate::bt_backend::LazyBtBackend;
use crate::cdn::CdnService;
use crate::context::SystemContext;
use crate::dispatcher::Dispatcher;
use crate::error::Result;
use crate::event_bus::EventBus;
use crate::manager::DownloadManager;
use crate::rate_limiter::RateLimiter;
use crate::services::{ConcurrencyManager, DiskIoService, SettingsService};
use crate::types::{AppSettings, TaskKind};

/// All initialized core subsystems. Each field is an Arc so it can be shared freely.
pub struct CoreSystems {
    pub context: Arc<SystemContext>,
    pub download_manager: Arc<DownloadManager>,
    #[cfg(feature = "bt")]
    pub bt_backend: Arc<LazyBtBackend>,
    pub registry: Arc<BackendRegistry>,
    pub dispatcher: Arc<Dispatcher>,
    pub event_bus: Arc<EventBus>,
    pub rate_limiter: Arc<RateLimiter>,
    pub settings: AppSettings,
    pub cdn_service: Arc<CdnService>,
    pub settings_service: Arc<SettingsService>,
    pub disk_io_service: Arc<DiskIoService>,
    pub concurrency: Arc<ConcurrencyManager>,
    /// Resume files removed from the pre-librqbit BT engine during bootstrap.
    /// The desktop client turns this into a one-time notice: those tasks cannot
    /// be restored, but the downloaded files are left untouched.
    pub legacy_bt_resume_files: usize,
    /// Path where a corrupted `downloads.redb` was backed up during startup, if any.
    pub quarantined_db_path: Option<PathBuf>,
    /// Pre-redb (`SQLite`) task database found on the last upgrade, if any.
    /// It is deliberately not imported: the desktop client turns this into a
    /// one-time notice and the server logs it.
    pub legacy_sqlite_db_path: Option<PathBuf>,
}

/// Detect the `downloads.db` left behind by releases that still used SQLite.
///
/// Only reported while the redb store does not exist yet, so the notice fires
/// on the first launch after upgrading instead of every start.
pub(crate) fn detect_legacy_sqlite_db(state_dir: &Path) -> Option<PathBuf> {
    let legacy = state_dir.join("downloads.db");
    let current = state_dir.join("downloads.redb");
    (legacy.is_file() && !current.exists()).then_some(legacy)
}

/// Initialize all core subsystems in the correct order.
/// This is the SINGLE canonical initialization sequence used by both
/// the desktop client and NAS server targets.
pub async fn bootstrap(state_dir: PathBuf) -> Result<CoreSystems> {
    let legacy_sqlite_db_path = detect_legacy_sqlite_db(&state_dir);
    if let Some(path) = &legacy_sqlite_db_path {
        tracing::warn!(
            path = %path.display(),
            "found a pre-redb SQLite task database; it is not imported, so its tasks will not be restored"
        );
    }
    let context = Arc::new(SystemContext::new(state_dir.clone())?);
    let settings = context.settings_service.get_blocking();

    let download_manager = DownloadManager::new(&context)?;
    let download_manager = Arc::new(download_manager);
    download_manager
        .scheduler
        .clone()
        .start_scheduler_loop(download_manager.clone());
    download_manager.resume_recovered_downloads().await;

    // Initialize BT backend using ConcurrencyManager slots. This is lazy: the
    // BT session (socket binds, DHT/LSD, resume-state load, blocklist parse)
    // starts in the background so app startup does not wait for it.
    #[cfg(not(feature = "bt"))]
    let legacy_bt_resume_files = 0usize;
    #[cfg(feature = "bt")]
    let (bt_backend, legacy_bt_resume_files) = {
        let bt_state_dir = state_dir.join("torrents");
        let bt_output_dir = state_dir.join("bt_files");
        tokio::fs::create_dir_all(&bt_state_dir).await?;
        tokio::fs::create_dir_all(&bt_output_dir).await?;
        let legacy_bt_resume_files = crate::bt_backend::take_legacy_resume_files(&bt_state_dir);
        let bt = Arc::new(LazyBtBackend::new(
            &settings,
            bt_state_dir,
            bt_output_dir,
            context.event_bus.clone(),
            context.db.clone(),
            context.concurrency.active_bt_count.clone(),
            context.concurrency.max_concurrent_bt.clone(),
        ));
        // Keep the persisted BT task index fresh whenever the engine runs, and
        // unload an idle engine in lightweight mode (a no-op otherwise).
        bt.spawn_index_sync_loop();
        bt.spawn_idle_supervisor();
        if !settings.bt.lightweight_mode || bt.has_unfinished_tasks() {
            // Eager mode always warms up; lightweight mode only warms up when a
            // previous session left unfinished work behind.
            bt.spawn_startup();
        }
        (bt, legacy_bt_resume_files)
    };

    // Create registry — register_arc so the registry shares the SAME Arc
    // instances as CoreSystems (no Clone-with-snapshot divergence).
    let mut registry = BackendRegistry::new();
    registry.register_arc(TaskKind::Http, download_manager.clone());
    #[cfg(feature = "bt")]
    registry.register_arc(TaskKind::Bt, bt_backend.clone());
    let registry = Arc::new(registry);

    // Initialize CDN service
    let cdn_service = Arc::new(CdnService::new());
    download_manager.set_cdn_accelerator(cdn_service.accelerator().clone());
    cdn_service.init_from_settings(&settings).await;

    // Dispatcher-side HTTP calls (tracker-list fetch, checksum probing) must
    // follow the same proxy / UA configuration as the download engine; a bare
    // `Client::builder()` here silently bypassed `settings.proxy`.
    let http_client = crate::http_client_factory::configure_client_builder(
        reqwest::Client::builder(),
        &settings,
    )?
    .redirect(reqwest::redirect::Policy::limited(5))
    .timeout(std::time::Duration::from_secs(15))
    .user_agent(concat!("limedl/", env!("CARGO_PKG_VERSION")))
    .build()
    .map_err(|e| {
        crate::error::DownloadError::Internal(format!("Failed to build HTTP client: {e}"))
    })?;

    let dispatcher = Arc::new(Dispatcher::full(
        registry.clone(),
        context.event_bus.clone(),
        context.settings_service.clone(),
        context.disk_io.clone(),
        context.concurrency.clone(),
        cdn_service.clone(),
        http_client,
    ));

    Ok(CoreSystems {
        context: context.clone(),
        download_manager,
        #[cfg(feature = "bt")]
        bt_backend,
        registry,
        dispatcher,
        event_bus: context.event_bus.clone(),
        rate_limiter: context.rate_limiter.clone(),
        settings,
        cdn_service,
        settings_service: context.settings_service.clone(),
        disk_io_service: context.disk_io.clone(),
        concurrency: context.concurrency.clone(),
        legacy_bt_resume_files,
        quarantined_db_path: context.db.quarantined_path().map(PathBuf::from),
        legacy_sqlite_db_path,
    })
}
