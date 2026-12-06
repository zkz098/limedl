//! Unclean-shutdown detection via a lightweight session marker file.
//!
//! `bootstrap` checks whether `<state_dir>/session.dirty` was left behind by a
//! previous process (indicating `SIGKILL`, OOM, or power loss) before writing
//! the current session's marker. `DownloadManager::shutdown` removes the marker
//! once buffers and the database WAL have been flushed cleanly.

use std::path::{Path, PathBuf};

/// File name of the session marker inside `state_dir`.
pub const SESSION_MARKER_FILE: &str = "session.dirty";

/// Return the full path of the session marker file for `state_dir`.
pub fn marker_path(state_dir: &Path) -> PathBuf {
    state_dir.join(SESSION_MARKER_FILE)
}

/// Check whether a previous session left a dirty marker, log a warning if so,
/// and write the marker for the current session.
pub fn check_and_mark_session(state_dir: &Path) -> bool {
    let path = marker_path(state_dir);
    let previous = std::fs::read_to_string(&path).ok();
    let unclean = previous.is_some() || path.exists();

    if unclean {
        let detail = previous
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .unwrap_or("<empty>");
        tracing::warn!(
            previous_session = %detail,
            marker = %path.display(),
            "previous session did not shut down cleanly; running recovery checks"
        );
    }

    if let Some(parent) = path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    let payload = format!(
        "pid={}\nstarted_at={}\n",
        std::process::id(),
        crate::crash::timestamp_utc()
    );
    if let Err(err) = std::fs::write(&path, payload) {
        tracing::warn!(
            marker = %path.display(),
            "failed to write session dirty marker: {err}"
        );
    }

    unclean
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clean_start_has_no_unclean_flag_and_creates_marker() {
        let dir = tempfile::tempdir().unwrap();
        assert!(!check_and_mark_session(dir.path()));
        let content = std::fs::read_to_string(marker_path(dir.path())).unwrap();
        assert!(content.contains("pid="));
        assert!(content.contains("started_at="));
    }

    #[test]
    fn existing_marker_reports_unclean_shutdown() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(
            marker_path(dir.path()),
            "pid=42\nstarted_at=2026-01-01T00:00:00Z\n",
        )
        .unwrap();
        assert!(check_and_mark_session(dir.path()));
        assert!(marker_path(dir.path()).exists());
    }
}
