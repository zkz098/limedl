//! Input validation and path-confinement helpers for agent-supplied parameters.
//!
//! limedl's Aria2 RPC `dir` option is intentionally unconfined for trusted UI
//! clients like AriaNg, so the MCP bridge enforces its own allowlist boundary:
//! callers may only select a relative `subdir` under `--download-root` (never
//! arbitrary absolute paths or `..` escapes).

use std::path::{Component, Path, PathBuf};

use thiserror::Error;
use url::Url;

#[derive(Debug, Error, PartialEq, Eq)]
pub enum ValidationError {
    #[error("invalid URL: {0}")]
    InvalidUrl(String),
    #[error("unsupported URL scheme '{0}'; only http, https, and magnet are allowed")]
    UnsupportedScheme(String),
    #[error("invalid subdir '{0}': {1}")]
    InvalidSubdir(String, &'static str),
    #[error("custom subdir is disabled because --download-root is not configured")]
    DownloadRootNotConfigured,
    #[error("invalid download root '{0}': {1}")]
    InvalidDownloadRoot(String, String),
    #[error("invalid file_name '{0}': {1}")]
    InvalidFileName(String, &'static str),
    #[error("invalid gid '{0}': expected 1..=64 hex characters")]
    InvalidGid(String),
}

/// Validate a download URI (HTTP, HTTPS, or Magnet).
pub fn validate_download_url(raw: &str) -> Result<String, ValidationError> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err(ValidationError::InvalidUrl("URL must not be empty".into()));
    }
    if trimmed.chars().any(char::is_control) {
        return Err(ValidationError::InvalidUrl(
            "URL must not contain control characters".into(),
        ));
    }

    let parsed = Url::parse(trimmed).map_err(|e| ValidationError::InvalidUrl(e.to_string()))?;
    let scheme = parsed.scheme().to_ascii_lowercase();
    match scheme.as_str() {
        "http" | "https" => {
            if parsed.host_str().is_none() {
                return Err(ValidationError::InvalidUrl(
                    "http/https URL must include a host".into(),
                ));
            }
            Ok(trimmed.to_string())
        }
        "magnet" => {
            if !trimmed[..].contains("xt=urn:btih:") && !trimmed[..].contains("xt=urn:btmh:") {
                return Err(ValidationError::InvalidUrl(
                    "magnet URI must include an xt=urn:btih: or xt=urn:btmh: info hash".into(),
                ));
            }
            Ok(trimmed.to_string())
        }
        other => Err(ValidationError::UnsupportedScheme(other.to_string())),
    }
}

/// Validate a single output file name (no directory components or separators).
pub fn validate_file_name(raw: Option<&str>) -> Result<Option<String>, ValidationError> {
    let Some(name) = raw.map(str::trim).filter(|s| !s.is_empty()) else {
        return Ok(None);
    };
    if name.contains('\0') || name.chars().any(char::is_control) {
        return Err(ValidationError::InvalidFileName(
            name.to_string(),
            "contains control characters",
        ));
    }
    if name.contains('/') || name.contains('\\') {
        return Err(ValidationError::InvalidFileName(
            name.to_string(),
            "must not contain path separators",
        ));
    }
    if name == "." || name == ".." {
        return Err(ValidationError::InvalidFileName(
            name.to_string(),
            "must not be '.' or '..'",
        ));
    }
    Ok(Some(name.to_string()))
}

/// Validate a task GID (hex string, 1..=64 chars).
pub fn validate_gid(raw: &str) -> Result<String, ValidationError> {
    let trimmed = raw.trim();
    if trimmed.is_empty() || trimmed.len() > 64 || !trimmed.chars().all(|c| c.is_ascii_hexdigit()) {
        return Err(ValidationError::InvalidGid(trimmed.to_string()));
    }
    Ok(trimmed.to_ascii_lowercase())
}

/// Resolve an optional relative `subdir` within `download_root`.
///
/// - When both are `None`, returns `Ok(None)` so limedl uses its own default dir.
/// - When `subdir` is `None` and `download_root` is `Some`, returns the canonicalized root.
/// - When `subdir` is `Some` and `download_root` is `None`, fails closed.
/// - When both are `Some`, rejects absolute paths, `..`, Windows drive prefixes,
///   and symlinks resolving outside `download_root`.
pub fn resolve_safe_dir(
    download_root: Option<&Path>,
    subdir: Option<&str>,
) -> Result<Option<String>, ValidationError> {
    let clean_sub = subdir.map(str::trim).filter(|s| !s.is_empty());

    let Some(root) = download_root else {
        return if clean_sub.is_some() {
            Err(ValidationError::DownloadRootNotConfigured)
        } else {
            Ok(None)
        };
    };

    let canonical_root = root.canonicalize().map_err(|e| {
        ValidationError::InvalidDownloadRoot(root.display().to_string(), e.to_string())
    })?;

    let Some(sub) = clean_sub else {
        return Ok(Some(canonical_root.to_string_lossy().into_owned()));
    };

    if sub.contains('\0') || sub.chars().any(char::is_control) {
        return Err(ValidationError::InvalidSubdir(
            sub.to_string(),
            "contains control characters",
        ));
    }
    if sub.starts_with('/') || sub.starts_with('\\') || is_windows_drive_prefix(sub) {
        return Err(ValidationError::InvalidSubdir(
            sub.to_string(),
            "must be a relative path under download_root",
        ));
    }

    let mut joined = PathBuf::from(&canonical_root);
    for component in Path::new(sub).components() {
        match component {
            Component::Normal(part) => joined.push(part),
            Component::CurDir => {}
            Component::ParentDir => {
                return Err(ValidationError::InvalidSubdir(
                    sub.to_string(),
                    "parent traversal '..' is not permitted",
                ));
            }
            Component::RootDir | Component::Prefix(_) => {
                return Err(ValidationError::InvalidSubdir(
                    sub.to_string(),
                    "absolute paths are not permitted",
                ));
            }
        }
    }

    // If the path (or any existing ancestor) exists on disk, canonicalize it to
    // catch symlinks pointing outside `canonical_root`.
    verify_no_symlink_escape(&canonical_root, &joined, sub)?;

    Ok(Some(joined.to_string_lossy().into_owned()))
}

fn is_windows_drive_prefix(s: &str) -> bool {
    let bytes = s.as_bytes();
    bytes.len() >= 2 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':'
}

fn verify_no_symlink_escape(
    canonical_root: &Path,
    candidate: &Path,
    raw_sub: &str,
) -> Result<(), ValidationError> {
    let mut probe = candidate;
    loop {
        if probe.exists() || probe.is_symlink() {
            let resolved = probe.canonicalize().map_err(|_| {
                ValidationError::InvalidSubdir(
                    raw_sub.to_string(),
                    "path could not be resolved safely",
                )
            })?;
            if !resolved.starts_with(canonical_root) {
                return Err(ValidationError::InvalidSubdir(
                    raw_sub.to_string(),
                    "path escapes download_root via symlink",
                ));
            }
            break;
        }
        match probe.parent() {
            Some(parent) if parent != probe => probe = parent,
            _ => break,
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accepts_http_https_and_magnet_urls() {
        assert!(validate_download_url("https://example.com/file.iso").is_ok());
        assert!(validate_download_url("http://127.0.0.1:8080/a.bin").is_ok());
        assert!(
            validate_download_url(
                "magnet:?xt=urn:btih:0123456789abcdef0123456789abcdef01234567&dn=test"
            )
            .is_ok()
        );
    }

    #[test]
    fn rejects_disallowed_schemes_and_malformed_urls() {
        assert!(validate_download_url("file:///etc/passwd").is_err());
        assert!(validate_download_url("ftp://example.com/a").is_err());
        assert!(validate_download_url("magnet:?dn=missing-hash").is_err());
        assert!(validate_download_url("").is_err());
        assert!(validate_download_url("https://").is_err());
    }

    #[test]
    fn validates_file_names() {
        assert_eq!(validate_file_name(None).unwrap(), None);
        assert_eq!(validate_file_name(Some("  ")).unwrap(), None);
        assert_eq!(
            validate_file_name(Some("ubuntu.iso")).unwrap().as_deref(),
            Some("ubuntu.iso")
        );
        assert!(validate_file_name(Some("../evil")).is_err());
        assert!(validate_file_name(Some("sub/file")).is_err());
        assert!(validate_file_name(Some("sub\\file")).is_err());
        assert!(validate_file_name(Some("..")).is_err());
    }

    #[test]
    fn validates_gids() {
        assert_eq!(validate_gid("AABB0123").unwrap(), "aabb0123");
        assert!(validate_gid("").is_err());
        assert!(validate_gid("not-hex").is_err());
    }

    #[test]
    fn confines_subdirs_to_download_root() {
        let root = tempfile::tempdir().unwrap();
        assert_eq!(resolve_safe_dir(None, None).unwrap(), None);
        assert_eq!(
            resolve_safe_dir(None, Some("models")),
            Err(ValidationError::DownloadRootNotConfigured)
        );
        assert!(resolve_safe_dir(Some(root.path()), Some("../escape")).is_err());
        assert!(resolve_safe_dir(Some(root.path()), Some("/etc")).is_err());
        assert!(resolve_safe_dir(Some(root.path()), Some("C:\\Windows")).is_err());

        let resolved = resolve_safe_dir(Some(root.path()), Some("models/checkpoints"))
            .unwrap()
            .unwrap();
        assert!(Path::new(&resolved).starts_with(root.path().canonicalize().unwrap()));
    }

    #[cfg(unix)]
    #[test]
    fn rejects_symlink_escape() {
        let root = tempfile::tempdir().unwrap();
        let outside = tempfile::tempdir().unwrap();
        std::os::unix::fs::symlink(outside.path(), root.path().join("escape")).unwrap();
        assert!(resolve_safe_dir(Some(root.path()), Some("escape/payload")).is_err());
    }
}
