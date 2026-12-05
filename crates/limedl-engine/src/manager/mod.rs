use std::{fs, io, net::IpAddr, path::PathBuf, sync::Arc};

use foldhash::HashMap;
use parking_lot::{Mutex, RwLock as ParkingRwLock};

use anyhow::Context;
use reqwest::{Client, Url};
use tokio::sync::{Notify, RwLock};
use tokio_util::sync::CancellationToken;
use uuid::Uuid;

use super::{
    aimd::AimdState,
    buffer_pool::{BufferPool, IoWorker},
    database::Database,
    error::{DownloadError, Result, io_error_with_path},
    event_bus::EventBus,
    http_executor::HttpExecutor,
    manifest::{CHUNK_SIZE, Manifest},
    rate_limiter::RateLimiter,
    scheduler::Scheduler,
    task_lifecycle::TaskLifecycle,
    types::{AppSettings, ChecksumMode, DownloadSnapshot, DownloadState, StartDownloadRequest},
};

use super::http_client_factory::build_http_client;
use super::now_ms;
use super::settings::resolve_user_agent;

use crate::download::{
    DEFAULT_RETRIES, initial_file_name_from_url, resolve_thread_settings, unique_destination_path,
};
pub use crate::download::{DownloadCore, ManagedDownload};

/// Maximum number of cached CDN clients before eviction.
const MAX_CDN_CLIENT_CACHE_SIZE: usize = 50;

// ── Sub-structures for field grouping ──────────────────────────────────

/// Runtime control signals for shutdown and scheduler rebalance coordination.
pub struct RuntimeControls {
    /// Cancellation token for graceful shutdown of scheduler loop and workers.
    pub shutdown_token: CancellationToken,
    /// Notify mechanism for triggering scheduler rebalance events.
    pub rebalance_notify: Arc<Notify>,
}

/// HTTP client infrastructure including CDN accelerator reference and client cache.
pub struct HttpClientInfra {
    /// Base HTTP client (reqwest), rebuilt when proxy/user-agent changes.
    client: Arc<RwLock<Client>>,
    /// CDN client cache keyed by (hostname, IP) for accelerated domain connections.
    pub cdn_client_cache: Arc<ParkingRwLock<HashMap<(String, IpAddr), Client>>>,
    /// Optional CDN accelerator for Cloudflare IP probing and DNS rewriting.
    cdn_accelerator: Arc<ParkingRwLock<Option<Arc<super::cdn::CdnAccelerator>>>>,
    /// Cross-task persistent Alt-Svc cache for HTTP/3 upgrades.
    pub alt_svc: Arc<super::alt_svc::AltSvcManager>,
}

/// File system paths for download state persistence and settings storage.
pub struct StateDirs {
    /// Directory for download state files (temp files, manifests).
    pub(crate) state_dir: PathBuf,
    /// Path to the settings.json file.
    pub(crate) settings_path: PathBuf,
}

impl StateDirs {
    /// Returns the state directory path (e.g. `<data>/downloads`).
    pub fn state_dir(&self) -> &PathBuf {
        &self.state_dir
    }

    /// Returns the settings.json path.
    pub fn settings_path(&self) -> &PathBuf {
        &self.settings_path
    }
}

pub struct DownloadManager {
    /// HTTP client infrastructure (client, CDN cache, CDN accelerator).
    pub http: HttpClientInfra,
    /// File system paths for state and settings.
    pub dirs: StateDirs,
    pub settings_service: Arc<crate::services::SettingsService>,
    pub concurrency: Arc<crate::services::ConcurrencyManager>,
    pub disk_io: Arc<crate::services::DiskIoService>,
    pub downloads: Arc<RwLock<HashMap<String, Arc<ManagedDownload>>>>,
    pub db: Arc<Database>,
    pub event_bus: Arc<EventBus>,
    pub rate_limiter: Arc<RateLimiter>,
    pub buffer_pool: Arc<BufferPool>,
    /// Dedicated I/O worker thread for file flush operations.
    pub io_worker: IoWorker,
    pub controls: RuntimeControls,
    /// HTTP download executor actor — handles probe, single/chunked download, finalize.
    pub http_executor: Arc<HttpExecutor>,
    /// Scheduler actor — handles background rebalance loop and thread allocation.
    pub scheduler: Arc<Scheduler>,
    /// Task lifecycle actor — handles state transitions, wait coordination, file ops,
    /// progress recording, and event emission.
    pub task_lifecycle: Arc<TaskLifecycle>,
}

impl Clone for DownloadManager {
    fn clone(&self) -> Self {
        Self {
            http: HttpClientInfra {
                client: self.http.client.clone(),
                cdn_client_cache: self.http.cdn_client_cache.clone(),
                cdn_accelerator: self.http.cdn_accelerator.clone(),
                alt_svc: self.http.alt_svc.clone(),
            },
            dirs: StateDirs {
                state_dir: self.dirs.state_dir.clone(),
                settings_path: self.dirs.settings_path.clone(),
            },
            settings_service: self.settings_service.clone(),
            concurrency: self.concurrency.clone(),
            disk_io: self.disk_io.clone(),
            downloads: self.downloads.clone(),
            db: self.db.clone(),
            controls: RuntimeControls {
                shutdown_token: self.controls.shutdown_token.clone(),
                rebalance_notify: self.controls.rebalance_notify.clone(),
            },
            event_bus: self.event_bus.clone(),
            rate_limiter: self.rate_limiter.clone(),
            buffer_pool: self.buffer_pool.clone(),
            io_worker: self.io_worker.clone(),
            http_executor: self.http_executor.clone(),
            scheduler: self.scheduler.clone(),
            task_lifecycle: self.task_lifecycle.clone(),
        }
    }
}

impl DownloadManager {
    /// Construct a DownloadManager reusing the shared infrastructure from SystemContext.
    pub fn new(context: &Arc<crate::context::SystemContext>) -> Result<Self> {
        let state_dir = context.state_dir.clone();
        fs::create_dir_all(&state_dir)?;

        let settings = context.settings_service.get_blocking();
        let client = build_http_client(&settings)?;

        let alt_svc = Arc::new(super::alt_svc::AltSvcManager::new(context.db.clone()));
        if let Err(e) = alt_svc.preload_from_db() {
            tracing::warn!("Failed to preload Alt-Svc cache from database: {e}");
        }
        alt_svc.clean_expired(crate::now_ms());

        let settings_path = state_dir
            .parent()
            .ok_or_else(|| {
                DownloadError::Internal(format!(
                    "state directory '{}' has no parent — cannot determine settings path",
                    state_dir.display()
                ))
            })?
            .join("settings.json");

        let manager = Self {
            http: HttpClientInfra {
                client: Arc::new(RwLock::new(client)),
                cdn_client_cache: Arc::new(ParkingRwLock::new(HashMap::default())),
                cdn_accelerator: Arc::new(ParkingRwLock::new(None)),
                alt_svc,
            },
            dirs: StateDirs {
                state_dir,
                settings_path,
            },
            settings_service: context.settings_service.clone(),
            concurrency: context.concurrency.clone(),
            disk_io: context.disk_io.clone(),
            downloads: Arc::new(RwLock::new(HashMap::default())),
            db: context.db.clone(),
            event_bus: context.event_bus.clone(),
            rate_limiter: context.rate_limiter.clone(),
            buffer_pool: context.buffer_pool.clone(),
            io_worker: context.io_worker.clone(),
            controls: RuntimeControls {
                shutdown_token: context.shutdown_token.clone(),
                rebalance_notify: context.concurrency.rebalance_notify.clone(),
            },
            http_executor: Arc::new(HttpExecutor),
            scheduler: Arc::new(Scheduler::new()),
            task_lifecycle: Arc::new(TaskLifecycle),
        };

        manager.load_downloads_from_db()?;
        Ok(manager)
    }

    /// Convenience constructor for tests/CLI that creates a SystemContext with given components.
    pub fn new_with_components(
        state_dir: PathBuf,
        rate_limiter: Arc<RateLimiter>,
        event_bus: Arc<EventBus>,
    ) -> Result<Self> {
        let context = Arc::new(crate::context::SystemContext::with_components(
            state_dir,
            rate_limiter,
            event_bus,
        )?);
        Self::new(&context)
    }

    pub async fn settings(&self) -> Result<AppSettings> {
        Ok(self.settings_service.get().await)
    }

    pub fn initial_settings(&self) -> AppSettings {
        self.settings_service.get_blocking()
    }

    pub fn settings_default_download_dir(&self) -> Option<String> {
        let dir = self
            .settings_service
            .get_blocking()
            .download
            .default_download_dir;
        if dir.is_empty() { None } else { Some(dir) }
    }

    /// Inject the CDN accelerator reference after both manager and accelerator are created.
    pub fn set_cdn_accelerator(&self, acc: Arc<super::cdn::CdnAccelerator>) {
        *self.http.cdn_accelerator.write() = Some(acc);
        // Clear CDN client cache since the accelerator IP has changed.
        self.http.cdn_client_cache.write().clear();
    }

    /// Resolve the HTTP client to use for a given URL.
    ///
    /// If CDN acceleration is enabled and an accelerated IP is available, this builds
    /// a domain-specific client that resolves the URL's hostname to the best Cloudflare IP.
    /// Otherwise falls back to the standard client.
    pub async fn resolve_client(&self, url: &str) -> (Client, bool, Option<String>) {
        // Clone CDN settings under the read lock, then drop it immediately.
        // This prevents blocking update_settings() during the DNS lookup below.
        let (cdn_enabled, cdn_active_ip) = {
            let settings = self.settings_service.get().await;
            (
                settings.cdn_acceleration.enabled,
                settings.cdn_acceleration.active_ip.clone(),
            )
        };

        if !cdn_enabled {
            tracing::debug!("resolve_client: CDN acceleration disabled");
            return (self.http.client.read().await.clone(), false, None);
        }

        // Get IP range cache from the accelerator (or None if no test has run yet).
        // `is_cloudflare_domain` will fall back to static ranges when cache is None.
        let accelerator = self.http.cdn_accelerator.read().clone();
        let ip_range_cache = match accelerator.as_ref() {
            Some(acc) => acc.ip_cache().await,
            None => None,
        };

        if !super::cdn::is_cloudflare_domain(url, ip_range_cache.as_ref()).await {
            tracing::debug!("resolve_client: domain is not Cloudflare, using standard client");
            return (self.http.client.read().await.clone(), false, None);
        }

        let Ok(parsed) = reqwest::Url::parse(url) else {
            tracing::debug!("resolve_client: failed to parse URL: {url}");
            return (self.http.client.read().await.clone(), false, None);
        };
        let Some(host) = parsed.host_str() else {
            tracing::debug!("resolve_client: no host in URL: {url}");
            return (self.http.client.read().await.clone(), false, None);
        };

        // IP resolution: in-memory accelerator → persisted settings fallback
        let ip = match accelerator.as_ref() {
            Some(acc) => match acc.active_ip().await {
                Some(ip) => {
                    tracing::debug!("resolve_client: using in-memory active IP: {ip}");
                    Some(ip)
                }
                None => cdn_active_ip
                    .as_deref()
                    .and_then(|s| s.parse::<std::net::IpAddr>().ok()),
            },
            None => cdn_active_ip
                .as_deref()
                .and_then(|s| s.parse::<std::net::IpAddr>().ok()),
        };

        if let Some(ip) = ip {
            // Check cache first
            let cache_key = (host.to_string(), ip);
            {
                let cache = self.http.cdn_client_cache.read();
                if let Some(cached_client) = cache.get(&cache_key) {
                    tracing::debug!("resolve_client: using cached CDN client for {host} via {ip}");
                    return (cached_client.clone(), true, Some(ip.to_string()));
                }
            }
            // Cache miss — build new accelerated client
            let settings = self.settings_service.get().await;
            match super::cdn::build_accelerated_client(host, ip, &settings) {
                Ok(accelerated) => {
                    tracing::info!("resolve_client: CDN acceleration active for {host} via {ip}");
                    {
                        let mut cache = self.http.cdn_client_cache.write();
                        if cache.len() >= MAX_CDN_CLIENT_CACHE_SIZE {
                            let count = cache.len();
                            tracing::info!(
                                "Cleared {count} CDN client cache entries (exceeded limit of {MAX_CDN_CLIENT_CACHE_SIZE})"
                            );
                            cache.clear();
                        }
                        cache.insert(cache_key, accelerated.clone());
                    }
                    return (accelerated, true, Some(ip.to_string()));
                }
                Err(e) => {
                    tracing::warn!(
                        "resolve_client: failed to build accelerated client for {host}: {e}, falling back to standard"
                    );
                }
            }
        } else {
            tracing::debug!("resolve_client: no active IP available for {host}");
        }

        (self.http.client.read().await.clone(), false, None)
    }

    pub async fn apply_settings(&self, settings: AppSettings) -> Result<AppSettings> {
        let current = self.settings_service.get().await;
        let normalized = self.settings_service.update(&settings).await?;

        // Apply non-client-affecting settings immediately
        self.rate_limiter
            .set_rate(normalized.global_speed_limit_bps);
        self.buffer_pool.update_limits(
            normalized.io_baseline.buffer_limit_mb,
            normalized.io_baseline.game_mode_buffer_mb,
            normalized.io_baseline.max_parallel_hdd,
            normalized.io_baseline.game_mode_max_parallel,
        );
        // NOTE: io_baseline.game_mode is #[serde(skip)] (runtime-only, never persisted).
        // Do not overwrite the current buffer_pool game_mode here; it is managed
        // exclusively via DiskIoService::toggle_game_mode() by the desktop UI
        // and would otherwise reset to `false` on every settings save.

        // Disk media overrides reach two places: the buffer mode (re-read per
        // download start) and the device queues (built once per device), so they
        // have to be pushed into the scheduler on every save too.
        self.disk_io
            .apply_overrides(&normalized.io_baseline.disk_type_overrides);

        // Only rebuild client when proxy or user-agent actually changed
        let client_changed = current.proxy.mode != normalized.proxy.mode
            || current.proxy.manual_url != normalized.proxy.manual_url
            || current.download.default_user_agent != normalized.download.default_user_agent;

        if client_changed {
            let next_client = build_http_client(&normalized)?;
            *self.http.client.write().await = next_client;
        }
        // Clear CDN client cache since settings may have changed the active IP
        self.http.cdn_client_cache.write().clear();

        self.scheduler.rebalance_allocations(self).await?;
        self.controls.rebalance_notify.notify_waiters();

        Ok(normalized)
    }

    pub async fn start(&self, request: StartDownloadRequest) -> Result<Uuid> {
        let url = Url::parse(&request.url)
            .map_err(|error| DownloadError::InvalidResponse(error.to_string()))?;
        if !matches!(url.scheme(), "http" | "https") {
            return Err(DownloadError::UnsupportedScheme);
        }

        let settings = self.settings_service.get().await;
        let download_id = Uuid::new_v4();
        let user_agent = resolve_user_agent(
            request.user_agent.as_deref(),
            &settings.download.default_user_agent,
        )?;
        let destination_dir = PathBuf::from(&request.destination_dir);
        if destination_dir.as_os_str().is_empty() {
            return Err(DownloadError::InvalidResponse(String::from(
                "download destination directory is not set",
            )));
        }
        if !destination_dir.is_absolute() {
            return Err(DownloadError::InvalidResponse(String::from(
                "download destination directory must be an absolute path",
            )));
        }
        // Validate path: reject paths with '..' traversal components
        // to prevent writes outside the intended download directory.
        {
            let mut normalized = std::path::PathBuf::new();
            for component in destination_dir.components() {
                match component {
                    std::path::Component::ParentDir => {
                        if !normalized.pop() {
                            // Can't go above root — already at root, which is suspicious
                            return Err(DownloadError::InvalidResponse(String::from(
                                "download destination directory must not escape its parent via '..'",
                            )));
                        }
                    }
                    std::path::Component::Normal(c) => {
                        normalized.push(c);
                    }
                    std::path::Component::CurDir => {
                        // '.' — stay in current directory, nothing to push
                    }
                    std::path::Component::RootDir | std::path::Component::Prefix(_) => {
                        normalized.push(component);
                    }
                }
            }
            // Re-check that the normalized path is still absolute
            if !normalized.is_absolute() {
                return Err(DownloadError::InvalidResponse(String::from(
                    "download destination directory resolves to a non-absolute path",
                )));
            }
        }
        tokio::fs::create_dir_all(&destination_dir)
            .await
            .map_err(|e| io_error_with_path(e, destination_dir.to_string_lossy()))?;

        let chosen_name = request
            .file_name
            .clone()
            .unwrap_or_else(|| initial_file_name_from_url(&request.url));
        let safe_name = sanitize_filename::sanitize(&chosen_name);
        if safe_name.is_empty() {
            return Err(DownloadError::MissingFileName);
        }

        let destination_path = unique_destination_path(&destination_dir, &safe_name);
        let temp_path = destination_dir.join(format!("{download_id}.part"));
        let supports_parallel = true;
        let (thread_mode, requested_thread_count, desired_thread_count, adaptive_profile) =
            resolve_thread_settings(&settings, &request, supports_parallel);
        let expected_checksum = request
            .expected_checksum
            .as_ref()
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty());

        let checksum_mode = match (request.checksum, &expected_checksum) {
            (Some(mode), _) => mode,
            (None, Some(_)) => ChecksumMode::Sha256,
            (None, None) => settings.download.default_checksum,
        };

        // Validate: if expected_checksum is provided, checksum_mode must not be None
        if expected_checksum.is_some() && checksum_mode == ChecksumMode::None {
            return Err(DownloadError::InvalidRequest(
                "checksum_mode is required when expected_checksum is provided".into(),
            ));
        }

        let thread_note = Some(String::from(
            crate::download::thread_notes::WAITING_FOR_RESPONSE,
        ));
        let now = now_ms();

        let mut manifest = Manifest {
            id: download_id.to_string(),
            url: request.url.clone(),
            final_url: request.url.clone(),
            user_agent,
            extra_headers: request.headers.clone().unwrap_or_default(),
            destination_dir: destination_dir.to_string_lossy().to_string(),
            file_name: safe_name.clone(),
            file_name_locked: request.file_name.is_some(),
            destination_path: destination_path.to_string_lossy().to_string(),
            temp_path: temp_path.to_string_lossy().to_string(),
            total_bytes: None,
            downloaded_bytes: 0,
            supports_ranges: false,
            chunk_size: CHUNK_SIZE,
            connection_count: 0,
            thread_mode,
            requested_thread_count,
            desired_thread_count,
            allocated_thread_count: Some(0),
            adaptive_profile_snapshot: adaptive_profile,
            thread_note,
            etag: None,
            last_modified: None,
            state: DownloadState::Queued,
            checksum_mode,
            checksum: None,
            expected_checksum,
            error: None,
            created_at_ms: now,
            updated_at_ms: now,
            chunks: Vec::new(),
            cdn_accelerated: false,
            cdn_node_ip: None,
            priority: request.priority.unwrap_or_default(),
            mirror_url: None,
            mirror_urls: Vec::new(),
            current_mirror_index: 0,
        };

        // If mirror URLs were populated by the commands layer, activate mirror mode
        if let Some(ref mirror_urls) = request.mirror_urls
            && !mirror_urls.is_empty()
        {
            manifest.mirror_urls = mirror_urls.clone();
            manifest.mirror_url = Some(mirror_urls[0].clone());
            manifest.final_url = mirror_urls[0].clone();
            manifest.current_mirror_index = 0;
        }

        let managed = Arc::new(ManagedDownload {
            core: Mutex::new(DownloadCore::new(manifest)),
            runtime: Mutex::new(None),
            aimd: Mutex::new(AimdState::initial(adaptive_profile, desired_thread_count)),
            stop_notify: Notify::new(),
            pieces: Mutex::new(None),
        });

        self.persist(managed.clone()).await?;
        self.downloads
            .write()
            .await
            .insert(download_id.to_string(), managed.clone());

        let dm = Arc::new(self.clone());
        self.task_lifecycle
            .spawn_download(dm, managed, request.max_retries.unwrap_or(DEFAULT_RETRIES))
            .await?;
        self.scheduler.rebalance_allocations(self).await?;
        self.controls.rebalance_notify.notify_waiters();

        Ok(download_id)
    }

    /// Set progressive Metalink piece verification info on an active managed download.
    pub async fn set_piece_verification(
        &self,
        id: &str,
        pieces: crate::metalink::PieceVerification,
    ) {
        if let Some(managed) = self.downloads.read().await.get(id) {
            *managed.pieces.lock() = Some(pieces);
        }
    }

    /// Look up a managed download from the active downloads map by ID.
    pub async fn get_managed(&self, download_id: &str) -> Result<Arc<ManagedDownload>> {
        self.task_lifecycle
            .get_from_map(self.downloads.as_ref(), download_id)
            .await
    }

    pub async fn pause(&self, download_id: &str) -> Result<DownloadSnapshot> {
        let managed = self.get_managed(download_id).await?;
        {
            let mut core = managed.lock_core();
            if !matches!(
                core.manifest.state,
                DownloadState::Downloading | DownloadState::Retrying | DownloadState::Queued
            ) {
                return Ok(core.snapshot());
            }
            core.manifest.state = DownloadState::Paused;
            core.manifest.connection_count = 0;
            core.manifest.allocated_thread_count = Some(0);
            core.manifest.updated_at_ms = now_ms();
            core.speed_tracker.reset();
        }

        let token = { managed.lock_runtime().clone() };
        if let Some(token) = token {
            token.cancel();
        }

        self.task_lifecycle.wait_until_stopped(&managed).await;
        self.persist(managed.clone()).await?;
        self.scheduler.rebalance_allocations(self).await?;
        self.controls.rebalance_notify.notify_waiters();
        Ok(self.task_lifecycle.build_snapshot(managed))
    }

    pub async fn cancel(&self, download_id: &str) -> Result<DownloadSnapshot> {
        let managed = self.get_managed(download_id).await?;

        let is_completed = {
            let core = managed.lock_core();
            core.manifest.state == DownloadState::Completed
        };

        if !is_completed {
            {
                let mut core = managed.lock_core();
                core.manifest.state = DownloadState::Canceled;
                core.manifest.connection_count = 0;
                core.manifest.allocated_thread_count = Some(0);
                core.manifest.updated_at_ms = now_ms();
            }

            let token = { managed.lock_runtime().clone() };
            if let Some(token) = &token {
                token.cancel();
            }
            if token.is_some() {
                self.task_lifecycle.wait_until_stopped(&managed).await;
            }
            self.task_lifecycle.cleanup_files(&managed)?;
        }

        // Remove from active list and trigger rebalance even when the
        // download already completed — otherwise queued tasks may never
        // be unblocked if the background scheduler loop hasn't ticked yet.
        self.downloads.write().await.remove(download_id);
        self.db
            .delete_download_async(download_id.to_string())
            .await
            .context("failed to delete canceled download from database")?;
        self.scheduler.rebalance_allocations(self).await?;
        self.controls.rebalance_notify.notify_waiters();
        Ok(self.task_lifecycle.build_snapshot(managed))
    }

    pub async fn remove(&self, download_id: &str) -> Result<DownloadSnapshot> {
        self.task_lifecycle
            .remove_internal(self, download_id, false)
            .await
    }

    pub async fn purge(&self, download_id: &str) -> Result<DownloadSnapshot> {
        self.task_lifecycle
            .remove_internal(self, download_id, true)
            .await
    }

    pub async fn open_in_explorer(&self, download_id: &str) -> Result<()> {
        let managed = self.get_managed(download_id).await?;
        let manifest = managed.lock_core().manifest.clone();
        let destination_path = PathBuf::from(&manifest.destination_path);
        let directory_path = PathBuf::from(&manifest.destination_dir);

        if destination_path.exists() {
            crate::platform::reveal_in_file_manager(&destination_path)?;
            return Ok(());
        }

        if directory_path.exists() {
            crate::platform::open_in_file_manager(&directory_path)?;
            return Ok(());
        }

        if let Some(parent) = destination_path.parent().filter(|p| p.exists()) {
            crate::platform::open_in_file_manager(parent)?;
            return Ok(());
        }

        Err(DownloadError::Io(io::Error::new(
            io::ErrorKind::NotFound,
            "download location does not exist",
        )))
    }

    pub async fn open_file(&self, download_id: &str) -> Result<()> {
        let managed = self.get_managed(download_id).await?;
        let manifest = managed.lock_core().manifest.clone();
        let destination_path = PathBuf::from(&manifest.destination_path);

        if !destination_path.exists() {
            return Err(DownloadError::Io(io::Error::new(
                io::ErrorKind::NotFound,
                "download file does not exist",
            )));
        }

        open::that(&destination_path)
            .map_err(|e| DownloadError::Io(io::Error::other(e.to_string())))?;
        Ok(())
    }

    pub async fn open_dir(&self, download_id: &str) -> Result<()> {
        let managed = self.get_managed(download_id).await?;
        let manifest = managed.lock_core().manifest.clone();
        let directory_path = PathBuf::from(&manifest.destination_dir);
        crate::platform::open_in_file_manager(&directory_path).map_err(DownloadError::Io)?;
        Ok(())
    }
}

mod backend;
mod persistence;
