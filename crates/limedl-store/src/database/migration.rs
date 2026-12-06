//! Schema migration and pre-migration backup for `downloads.redb`.

use std::path::{Path, PathBuf};

use anyhow::{Context, Result, bail};
use redb::{Durability, ReadableDatabase, ReadableTable, WriteTransaction};

use super::schema::{ACTIVE_DOWNLOADS, CHUNK_PROGRESS, META, SCHEMA_VERSION, TERMINAL_DOWNLOADS};

/// Maximum number of pre-migration backup files retained alongside `downloads.redb`.
const MAX_MIGRATION_BACKUPS: usize = 3;

/// Verify or migrate `core_db` to [`SCHEMA_VERSION`].
///
/// - Fresh database (`schema_version` absent): records `SCHEMA_VERSION` and
///   ensures all core tables exist.
/// - Matching version (`version == SCHEMA_VERSION`): ensures core tables exist.
/// - Newer version (`version > SCHEMA_VERSION`): fails closed with a clear
///   downgrade error rather than mutating unknown data.
/// - Older version (`version < SCHEMA_VERSION`): copies `db_path` to a
///   timestamped backup file first (when file-backed), then runs sequential
///   per-version migration steps up to `SCHEMA_VERSION`.
pub(crate) fn init_and_migrate_core_schema(
    mut db: redb::Database,
    db_path: Option<&Path>,
) -> Result<redb::Database> {
    let existing_version = read_schema_version(&db)?;
    match existing_version {
        None => {
            let mut tx = db
                .begin_write()
                .context("failed to begin core table init")?;
            tx.set_durability(Durability::Immediate)?;
            {
                let mut meta = tx.open_table(META)?;
                meta.insert("schema_version", SCHEMA_VERSION)?;
                ensure_core_tables(&tx)?;
            }
            tx.commit().context("failed to commit core table init")?;
        }
        Some(version) if version == SCHEMA_VERSION => {
            let tx = db
                .begin_write()
                .context("failed to begin core table check")?;
            ensure_core_tables(&tx)?;
            tx.commit().context("failed to commit core table check")?;
        }
        Some(version) if version > SCHEMA_VERSION => {
            bail!(
                "unsupported downloads.redb schema version {version} (expected {SCHEMA_VERSION}); \
                 downgrade is not supported"
            );
        }
        Some(mut version) => {
            if let Some(path) = db_path {
                // Close `redb::Database` before copying so Windows releases its
                // exclusive file lock (`ERROR_LOCK_VIOLATION`, os error 33).
                drop(db);
                let backup = backup_before_migration(path, version)?;
                tracing::info!(
                    from_version = version,
                    to_version = SCHEMA_VERSION,
                    backup = %backup.display(),
                    "created pre-migration backup of downloads.redb"
                );
                db = redb::Database::open(path).with_context(|| {
                    format!(
                        "failed to reopen {} after pre-migration backup",
                        path.display()
                    )
                })?;
            }
            while version < SCHEMA_VERSION {
                apply_migration_step(&db, version)?;
                version += 1;
            }
        }
    }
    Ok(db)
}

fn read_schema_version(db: &redb::Database) -> Result<Option<u64>> {
    let tx = db
        .begin_read()
        .context("failed to begin schema version read")?;
    let table = match tx.open_table(META) {
        Ok(table) => table,
        Err(redb::TableError::TableDoesNotExist(_)) => return Ok(None),
        Err(err) => return Err(err).context("failed to open meta table"),
    };
    let version = table
        .get("schema_version")
        .context("failed to read schema_version")?
        .map(|v| v.value());
    Ok(version)
}

fn ensure_core_tables(tx: &WriteTransaction) -> Result<()> {
    let _ = tx.open_table(ACTIVE_DOWNLOADS)?;
    let _ = tx.open_table(TERMINAL_DOWNLOADS)?;
    let _ = tx.open_table(CHUNK_PROGRESS)?;
    Ok(())
}

/// Apply one forward migration step from `from_version` to `from_version + 1`.
fn apply_migration_step(db: &redb::Database, from_version: u64) -> Result<()> {
    let target_version = from_version + 1;
    let mut tx = db.begin_write().with_context(|| {
        format!("failed to begin schema migration v{from_version} -> v{target_version}")
    })?;
    tx.set_durability(Durability::Immediate)?;
    {
        match from_version {
            // v0 -> v1: legacy unversioned or v0 store; ensure all v1 core tables exist.
            0 => {
                ensure_core_tables(&tx)?;
            }
            other => {
                bail!("no migration path from schema version {other} to {target_version}");
            }
        }
        let mut meta = tx.open_table(META)?;
        meta.insert("schema_version", target_version)?;
    }
    tx.commit().with_context(|| {
        format!("failed to commit schema migration v{from_version} -> v{target_version}")
    })?;
    tracing::info!("migrated downloads.redb schema from v{from_version} to v{target_version}");
    Ok(())
}

/// Copy `path` to `<path>.v<from_version>.bak-<timestamp>` before migrating,
/// and prune older migration backups beyond [`MAX_MIGRATION_BACKUPS`].
pub(crate) fn backup_before_migration(path: &Path, from_version: u64) -> Result<PathBuf> {
    let stamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|elapsed| elapsed.as_millis())
        .unwrap_or(0);
    let mut name = path.as_os_str().to_os_string();
    name.push(format!(".v{from_version}.bak-{stamp}"));
    let backup_path = PathBuf::from(name);

    std::fs::copy(path, &backup_path).with_context(|| {
        format!(
            "failed to back up {} to {} before schema migration",
            path.display(),
            backup_path.display()
        )
    })?;
    prune_old_migration_backups(path, MAX_MIGRATION_BACKUPS);
    Ok(backup_path)
}

fn prune_old_migration_backups(db_path: &Path, keep: usize) {
    let Some(parent) = db_path.parent() else {
        return;
    };
    let Some(base_name) = db_path.file_name().and_then(|n| n.to_str()) else {
        return;
    };
    let prefix = format!("{base_name}.v");
    let Ok(entries) = std::fs::read_dir(parent) else {
        return;
    };
    let mut backups: Vec<(std::time::SystemTime, PathBuf)> = entries
        .filter_map(|e| e.ok())
        .filter_map(|entry| {
            let name = entry.file_name();
            let name_str = name.to_str()?;
            if !name_str.starts_with(&prefix) || !name_str.contains(".bak-") {
                return None;
            }
            let modified = entry
                .metadata()
                .ok()
                .and_then(|m| m.modified().ok())
                .unwrap_or(std::time::UNIX_EPOCH);
            Some((modified, entry.path()))
        })
        .collect();

    if backups.len() <= keep {
        return;
    }
    backups.sort_by_key(|a| std::cmp::Reverse(a.0));
    for (_, old_path) in backups.into_iter().skip(keep) {
        let _ = std::fs::remove_file(old_path);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn schema_migration_rejects_newer_version() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("downloads.redb");
        let db = redb::Database::create(&path).unwrap();
        {
            let tx = db.begin_write().unwrap();
            let mut meta = tx.open_table(META).unwrap();
            meta.insert("schema_version", SCHEMA_VERSION + 1).unwrap();
            drop(meta);
            tx.commit().unwrap();
        }
        let err = init_and_migrate_core_schema(db, Some(&path)).unwrap_err();
        assert!(
            err.to_string()
                .contains("unsupported downloads.redb schema version")
        );
    }

    #[test]
    fn schema_migration_v0_to_v1_creates_backup_and_upgrades() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("downloads.redb");
        let db = redb::Database::create(&path).unwrap();
        {
            let tx = db.begin_write().unwrap();
            let mut meta = tx.open_table(META).unwrap();
            meta.insert("schema_version", 0).unwrap();
            drop(meta);
            tx.commit().unwrap();
        }

        let db = init_and_migrate_core_schema(db, Some(&path)).unwrap();
        assert_eq!(read_schema_version(&db).unwrap(), Some(SCHEMA_VERSION));

        let backups: Vec<_> = std::fs::read_dir(dir.path())
            .unwrap()
            .filter_map(|e| e.ok())
            .filter(|e| e.file_name().to_string_lossy().contains(".v0.bak-"))
            .collect();
        assert_eq!(backups.len(), 1);
    }
}
