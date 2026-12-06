use std::io;

use crate::error::{DownloadError, Result};
use crate::protocol::TaskLocation;
use crate::types::TaskId;

/// Strategy for executing desktop shell actions (`open_in_explorer`,
/// `open_file`, `open_dir`) outside protocol backends.
pub trait ShellOpener: Send + Sync {
    fn open_in_explorer(&self, task_id: &TaskId, loc: &TaskLocation) -> Result<()>;
    fn open_file(&self, task_id: &TaskId, loc: &TaskLocation) -> Result<()>;
    fn open_dir(&self, task_id: &TaskId, loc: &TaskLocation) -> Result<()>;
}

/// Production [`ShellOpener`] backed by the OS file manager and `open::that`.
#[derive(Debug, Default, Clone, Copy)]
pub struct OsShellOpener;

impl ShellOpener for OsShellOpener {
    fn open_in_explorer(&self, _task_id: &TaskId, loc: &TaskLocation) -> Result<()> {
        if loc.destination_path.exists() {
            crate::platform::reveal_in_file_manager(&loc.destination_path)?;
            return Ok(());
        }
        if loc.destination_dir.exists() {
            crate::platform::open_in_file_manager(&loc.destination_dir)?;
            return Ok(());
        }
        if let Some(parent) = loc.destination_path.parent().filter(|p| p.exists()) {
            crate::platform::open_in_file_manager(parent)?;
            return Ok(());
        }
        Err(DownloadError::Io(io::Error::new(
            io::ErrorKind::NotFound,
            "download location does not exist",
        )))
    }

    fn open_file(&self, _task_id: &TaskId, loc: &TaskLocation) -> Result<()> {
        if loc.destination_path.is_dir() {
            return Err(DownloadError::Io(io::Error::new(
                io::ErrorKind::InvalidInput,
                "Cannot open a multi-file torrent as a single file. Use Open Folder instead.",
            )));
        }
        if !loc.destination_path.exists() {
            return Err(DownloadError::Io(io::Error::new(
                io::ErrorKind::NotFound,
                "download file does not exist",
            )));
        }
        open::that(&loc.destination_path)
            .map_err(|e| DownloadError::Io(io::Error::other(e.to_string())))?;
        Ok(())
    }

    fn open_dir(&self, _task_id: &TaskId, loc: &TaskLocation) -> Result<()> {
        crate::platform::open_in_file_manager(&loc.destination_dir).map_err(DownloadError::Io)?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    #[test]
    fn os_shell_opener_rejects_missing_location_and_directory_as_file() {
        let opener = OsShellOpener;
        let id = TaskId::Http(uuid::Uuid::nil());

        let missing = TaskLocation {
            destination_path: PathBuf::from("/definitely/missing/limedl-file.bin"),
            destination_dir: PathBuf::from("/definitely/missing"),
        };
        assert!(opener.open_in_explorer(&id, &missing).is_err());
        assert!(opener.open_file(&id, &missing).is_err());

        let dir = tempfile::tempdir().unwrap();
        let dir_loc = TaskLocation {
            destination_path: dir.path().to_path_buf(),
            destination_dir: dir.path().to_path_buf(),
        };
        let err = opener.open_file(&id, &dir_loc).unwrap_err();
        match err {
            DownloadError::Io(io_err) => assert_eq!(io_err.kind(), io::ErrorKind::InvalidInput),
            other => panic!("expected InvalidInput error, got {other:?}"),
        }
    }
}
