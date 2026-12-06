//! Startup cleanup of orphaned temporary files, stale `.part.corrupt` /
//! `.finalizing.*` artifacts, and excess quarantined database copies.

use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

use super::DownloadManager;

/// Retention for orphaned `<uuid>.part` files not belonging to any tracked task.
const ORPHAN_PART_MAX_AGE: Duration = Duration::from_secs(24 * 60 * 60);
/// Retention for `.part.corrupt` diagnostic files.
const CORRUPT_PART_MAX_AGE: Duration = Duration::from_secs(7 * 24 * 60 * 60);
/// Retention for `.finalizing.<pid>.*.tmp` staging files from dead processes.
const STALE_FINALIZING_MAX_AGE: Duration = Duration::from_secs(60 * 60);
/// Maximum number of `downloads.redb.corrupt-*` files kept in `state_dir`.
const MAX_QUARANTINED_DBS: usize = 3;

#[derive(Debug, Default, PartialEq, Eq)]
pub(crate) struct CleanupStats {
    pub(crate) removed_orphan_parts: usize,
    pub(crate) removed_corrupt_parts: usize,
    pub(crate) removed_finalizing: usize,
    pub(crate) removed_quarantined_dbs: usize,
}

impl DownloadManager {
    /// Spawn a background cleanup pass for orphaned temporary files and stale
    /// quarantine/corrupt artifacts.
    pub(crate) async fn spawn_orphan_cleanup(&self) {
        let mut scan_dirs: HashSet<PathBuf> = HashSet::new();
        let mut known_temps: HashSet<PathBuf> = HashSet::new();

        let default_dir = self
            .settings_service
            .get()
            .await
            .download
            .default_download_dir;
        if !default_dir.trim().is_empty() {
            scan_dirs.insert(PathBuf::from(default_dir));
        }

        {
            let downloads = self.downloads.read().await;
            for managed in downloads.values() {
                let core = managed.lock_core();
                let temp = PathBuf::from(&core.manifest.temp_path);
                if let Some(parent) = temp.parent()
                    && !parent.as_os_str().is_empty()
                {
                    scan_dirs.insert(parent.to_path_buf());
                }
                known_temps.insert(temp);
                let dest = PathBuf::from(&core.manifest.destination_path);
                if let Some(parent) = dest.parent()
                    && !parent.as_os_str().is_empty()
                {
                    scan_dirs.insert(parent.to_path_buf());
                }
            }
        }

        let state_dir = self.dirs.state_dir.clone();
        let current_pid = std::process::id();
        tokio::task::spawn_blocking(move || {
            let stats = cleanup_orphaned_artifacts(
                &scan_dirs,
                &known_temps,
                &state_dir,
                current_pid,
                SystemTime::now(),
                ORPHAN_PART_MAX_AGE,
                CORRUPT_PART_MAX_AGE,
                STALE_FINALIZING_MAX_AGE,
            );
            let total = stats.removed_orphan_parts
                + stats.removed_corrupt_parts
                + stats.removed_finalizing
                + stats.removed_quarantined_dbs;
            if total > 0 {
                tracing::info!(
                    orphan_parts = stats.removed_orphan_parts,
                    corrupt_parts = stats.removed_corrupt_parts,
                    finalizing = stats.removed_finalizing,
                    quarantined_dbs = stats.removed_quarantined_dbs,
                    "cleaned up orphaned download artifacts"
                );
            }
        });
    }
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn cleanup_orphaned_artifacts(
    scan_dirs: &HashSet<PathBuf>,
    known_temps: &HashSet<PathBuf>,
    state_dir: &Path,
    current_pid: u32,
    now: SystemTime,
    orphan_part_max_age: Duration,
    corrupt_part_max_age: Duration,
    finalizing_max_age: Duration,
) -> CleanupStats {
    let mut stats = CleanupStats::default();
    let known_corrupts: HashSet<PathBuf> = known_temps
        .iter()
        .map(|p| p.with_extension("part.corrupt"))
        .collect();

    for dir in scan_dirs {
        cleanup_dir_entries(
            dir,
            known_temps,
            &known_corrupts,
            current_pid,
            now,
            orphan_part_max_age,
            corrupt_part_max_age,
            finalizing_max_age,
            &mut stats,
        );
    }

    stats.removed_quarantined_dbs = prune_quarantined_dbs(state_dir, MAX_QUARANTINED_DBS);
    stats
}

#[allow(clippy::too_many_arguments)]
fn cleanup_dir_entries(
    dir: &Path,
    known_temps: &HashSet<PathBuf>,
    known_corrupts: &HashSet<PathBuf>,
    current_pid: u32,
    now: SystemTime,
    orphan_part_max_age: Duration,
    corrupt_part_max_age: Duration,
    finalizing_max_age: Duration,
    stats: &mut CleanupStats,
) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if !path.is_file() {
            continue;
        }
        let Some(name) = path.file_name().and_then(|n| n.to_str()) else {
            continue;
        };
        let age = entry
            .metadata()
            .ok()
            .and_then(|m| m.modified().ok())
            .and_then(|mtime| now.duration_since(mtime).ok());

        if is_stale_finalizing_file(name, current_pid, age, finalizing_max_age) {
            if std::fs::remove_file(&path).is_ok() {
                stats.removed_finalizing += 1;
            }
        } else if name.ends_with(".part.corrupt") {
            let stale =
                !known_corrupts.contains(&path) || age.is_some_and(|a| a >= corrupt_part_max_age);
            if stale && std::fs::remove_file(&path).is_ok() {
                stats.removed_corrupt_parts += 1;
            }
        } else if is_uuid_part_filename(name)
            && !known_temps.contains(&path)
            && age.is_some_and(|a| a >= orphan_part_max_age)
            && std::fs::remove_file(&path).is_ok()
        {
            stats.removed_orphan_parts += 1;
        }
    }
}

fn is_uuid_part_filename(name: &str) -> bool {
    let Some(stem) = name.strip_suffix(".part") else {
        return false;
    };
    uuid::Uuid::parse_str(stem).is_ok()
}

fn is_stale_finalizing_file(
    name: &str,
    current_pid: u32,
    age: Option<Duration>,
    max_age: Duration,
) -> bool {
    let Some((_, rest)) = name.split_once(".finalizing.") else {
        return false;
    };
    let Some(rest) = rest.strip_suffix(".tmp") else {
        return false;
    };
    let mut parts = rest.split('.');
    let Some(pid_str) = parts.next() else {
        return false;
    };
    let Ok(pid) = pid_str.parse::<u32>() else {
        return false;
    };
    if pid != current_pid {
        return true;
    }
    age.is_some_and(|a| a >= max_age)
}

fn prune_quarantined_dbs(state_dir: &Path, keep: usize) -> usize {
    let Ok(entries) = std::fs::read_dir(state_dir) else {
        return 0;
    };
    let mut quarantined: Vec<(SystemTime, PathBuf)> = entries
        .flatten()
        .filter_map(|entry| {
            let name = entry.file_name();
            let name_str = name.to_str()?;
            if !name_str.starts_with("downloads.redb.corrupt-") {
                return None;
            }
            let modified = entry
                .metadata()
                .ok()
                .and_then(|m| m.modified().ok())
                .unwrap_or(SystemTime::UNIX_EPOCH);
            Some((modified, entry.path()))
        })
        .collect();

    if quarantined.len() <= keep {
        return 0;
    }
    quarantined.sort_by_key(|a| std::cmp::Reverse(a.0));
    let mut removed = 0;
    for (_, path) in quarantined.into_iter().skip(keep) {
        if std::fs::remove_file(path).is_ok() {
            removed += 1;
        }
    }
    removed
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cleanup_removes_orphans_but_preserves_known_and_user_files() {
        let root =
            std::env::temp_dir().join(format!("limedl_cleanup_test_{}", uuid::Uuid::new_v4()));
        let dir_path = root.join("downloads");
        let state_dir_path = root.join("state");
        std::fs::create_dir_all(&dir_path).unwrap();
        std::fs::create_dir_all(&state_dir_path).unwrap();

        let known_id = uuid::Uuid::new_v4();
        let orphan_id = uuid::Uuid::new_v4();
        let known_part = dir_path.join(format!("{known_id}.part"));
        let orphan_part = dir_path.join(format!("{orphan_id}.part"));
        let user_part = dir_path.join("custom_user_file.part");
        let stale_finalizing = dir_path.join("movie.mp4.finalizing.999999.0.tmp");
        let orphan_corrupt = dir_path.join(format!("{orphan_id}.part.corrupt"));

        for p in [
            &known_part,
            &orphan_part,
            &user_part,
            &stale_finalizing,
            &orphan_corrupt,
        ] {
            std::fs::write(p, b"data").unwrap();
        }

        for i in 0..5 {
            let q = state_dir_path.join(format!("downloads.redb.corrupt-100{i}"));
            std::fs::write(q, b"bad").unwrap();
        }

        let mut dirs = HashSet::new();
        dirs.insert(dir_path.clone());
        let mut known = HashSet::new();
        known.insert(known_part.clone());

        let stats = cleanup_orphaned_artifacts(
            &dirs,
            &known,
            &state_dir_path,
            1, // current_pid != 999999
            SystemTime::now() + Duration::from_secs(5),
            Duration::from_secs(0),
            Duration::from_secs(0),
            Duration::from_secs(0),
        );

        assert_eq!(stats.removed_orphan_parts, 1);
        assert_eq!(stats.removed_corrupt_parts, 1);
        assert_eq!(stats.removed_finalizing, 1);
        assert_eq!(stats.removed_quarantined_dbs, 2);

        assert!(known_part.exists());
        assert!(user_part.exists());
        assert!(!orphan_part.exists());
        assert!(!orphan_corrupt.exists());
        assert!(!stale_finalizing.exists());

        let _ = std::fs::remove_dir_all(&root);
    }
}
