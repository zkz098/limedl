//! # Crate layout after the split
//!
//! The foundation layer — domain types, settings, errors, events, the download
//! manifest and the `DownloadBackend` contract — moved to the `limedl-types`
//! crate. The module re-exports below keep every historical path
//! (`limedl_core::types::TaskId`, `crate::error::DownloadError`, …) resolving,
//! so the ~11 500 lines of tests in this crate and the three frontends
//! (`limedl-native`, `limedl-server`, `limedl-rpc`) did not have to be touched.

pub mod backend_registry;
pub mod bootstrap;
#[cfg(feature = "bt")]
use limedl_bt as bt_backend;
pub mod crash;
pub mod dispatcher;
pub mod logging;
pub mod shutdown_marker;

// Crate-internal module aliases for `limedl-core` itself and its ~11.5k lines
// of `src/tests/`. External crates depend on `limedl-types`, `limedl-disk`,
// `limedl-store`, `limedl-http`, `limedl-engine`, and `limedl-bt` directly.
#[cfg(all(test, feature = "bt"))]
use limedl_types::lock;
#[cfg(any(test, feature = "test-utils"))]
use limedl_types::manifest;
#[cfg(test)]
use limedl_types::now_ms;
use limedl_types::{checksum, error, event_bus, platform, protocol, settings, types, url_rewrite};

#[cfg(test)]
use limedl_disk::{buffer_pool, io_scheduler};
use limedl_disk::{file_ops, services};

#[cfg(test)]
use limedl_store::database;

use limedl_http::{http_client_factory, rate_limiter};

#[cfg(any(test, feature = "test-utils"))]
use limedl_engine::{bbr_pcc, download};
use limedl_engine::{cdn, context, manager};
#[cfg(test)]
use limedl_engine::{http_executor, metalink, persistence};

/// Fixtures that need the manager facade (see the module docs).
#[cfg(any(test, feature = "test-utils"))]
pub mod testing;

#[cfg(test)]
use limedl_testkit as test_harness;

pub use backend_registry::BackendRegistry;
#[cfg(all(test, feature = "bt"))]
use bt_backend::RqbitBtBackend;
pub use dispatcher::Dispatcher;
#[cfg(test)]
use event_bus::EventBus;
pub use logging::init_logging;
#[cfg(test)]
use manager::DownloadManager;
#[cfg(test)]
use protocol::DownloadBackend;
#[cfg(test)]
use rate_limiter::RateLimiter;

// The Aria2 JSON-RPC layer is `limedl-rpc` now, a crate *above* this one: it
// speaks to the engine through `Dispatcher`/`SystemContext`, so the dependency
// runs one way and `axum`/`tower-http`/`argon2` are no longer in this graph.

#[cfg(test)]
mod tests;
