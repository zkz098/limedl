use std::path::PathBuf;

use super::error::{DownloadError, Result};
use super::types::ChecksumMode;

pub mod detect;
pub use detect::{
    detect_checksum_from_headers, detect_sha256, parse_sha256_file, parse_sha256sums,
};

pub enum ChecksumHasher {
    Blake3(Box<blake3::Hasher>),
    Sha256(sha2::Sha256),
    Sha512(sha2::Sha512),
}

impl ChecksumHasher {
    pub fn new(mode: ChecksumMode) -> Result<Self> {
        match mode {
            ChecksumMode::None => Err(DownloadError::InvalidResponse(
                "checksum mode is None but hashing was reached".into(),
            )),
            ChecksumMode::Blake3 => Ok(Self::Blake3(Box::new(blake3::Hasher::new()))),
            ChecksumMode::Sha256 => {
                use sha2::Digest;
                Ok(Self::Sha256(sha2::Sha256::new()))
            }
            ChecksumMode::Sha512 => {
                use sha2::Digest;
                Ok(Self::Sha512(sha2::Sha512::new()))
            }
        }
    }

    pub fn update(&mut self, bytes: &[u8]) {
        match self {
            Self::Blake3(hasher) => {
                hasher.update(bytes);
            }
            Self::Sha256(hasher) => {
                use sha2::Digest;
                hasher.update(bytes);
            }
            Self::Sha512(hasher) => {
                use sha2::Digest;
                hasher.update(bytes);
            }
        }
    }

    pub fn finalize(self) -> String {
        match self {
            Self::Blake3(hasher) => hasher.finalize().to_hex().to_string(),
            Self::Sha256(hasher) => {
                use sha2::Digest;
                hex_lower(&hasher.finalize())
            }
            Self::Sha512(hasher) => {
                use sha2::Digest;
                hex_lower(&hasher.finalize())
            }
        }
    }
}

/// Lowercase hex encoding of a fixed-size SHA-2 digest.
fn hex_lower(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{:02x}", b)).collect()
}

/// Compute checksum from ordered byte slices (for in-memory buffer use).
pub fn hash_slices(mode: ChecksumMode, slices: &[&[u8]]) -> String {
    use blake3::Hasher;

    match mode {
        ChecksumMode::None => String::new(),
        ChecksumMode::Blake3 => {
            let mut hasher = Hasher::new();
            for slice in slices {
                hasher.update(slice);
            }
            hasher.finalize().to_hex().to_string()
        }
        ChecksumMode::Sha256 => {
            use sha2::{Digest, Sha256};
            let mut hasher = Sha256::new();
            for slice in slices {
                hasher.update(slice);
            }
            hex_lower(&hasher.finalize())
        }
        ChecksumMode::Sha512 => {
            use sha2::{Digest, Sha512};
            let mut hasher = Sha512::new();
            for slice in slices {
                hasher.update(slice);
            }
            hex_lower(&hasher.finalize())
        }
    }
}

/// Combined cryptographic digests computed in a single streaming pass.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MultiChecksumDigests {
    pub blake3: String,
    pub sha256: String,
    pub sha512: String,
    pub total_bytes: u64,
}

pub async fn calculate_checksum(path: PathBuf, mode: ChecksumMode) -> Result<String> {
    calculate_checksum_with_progress(path, mode, |_, _| {}).await
}

pub async fn calculate_checksum_with_progress<F>(
    path: PathBuf,
    mode: ChecksumMode,
    on_progress: F,
) -> Result<String>
where
    F: Fn(u64, u64) + Send + Sync + 'static,
{
    tokio::task::spawn_blocking(move || -> Result<String> {
        use std::io::Read;

        let mut file = std::fs::File::open(&path)?;
        let total_bytes = file.metadata().map(|m| m.len()).unwrap_or(0);
        let mut hasher = ChecksumHasher::new(mode)?;
        let mut buffer = vec![0_u8; 2 * 1024 * 1024];
        let mut processed = 0u64;
        let mut last_reported = 0u64;

        loop {
            let read = file.read(&mut buffer)?;
            if read == 0 {
                break;
            }
            hasher.update(&buffer[..read]);
            processed += read as u64;

            if processed.saturating_sub(last_reported) >= 4 * 1024 * 1024
                || (total_bytes > 0 && processed >= total_bytes)
            {
                on_progress(processed, total_bytes);
                last_reported = processed;
            }
        }

        if total_bytes > 0 && last_reported < total_bytes {
            on_progress(processed, total_bytes);
        }

        Ok(hasher.finalize())
    })
    .await
    .map_err(|error| DownloadError::Internal(format!("checksum computation failed: {error}")))?
}

/// Compute BLAKE3, SHA-256, and SHA-512 in a single sequential read pass with
/// cancellation support and periodic progress callbacks.
pub async fn calculate_multi_checksum_with_progress<F>(
    path: PathBuf,
    cancel: std::sync::Arc<std::sync::atomic::AtomicBool>,
    on_progress: F,
) -> Result<MultiChecksumDigests>
where
    F: Fn(u64, u64) + Send + Sync + 'static,
{
    tokio::task::spawn_blocking(move || -> Result<MultiChecksumDigests> {
        use sha2::Digest;
        use std::io::Read;
        use std::sync::atomic::Ordering;

        let metadata = std::fs::metadata(&path)?;
        if metadata.is_dir() {
            return Err(DownloadError::InvalidRequest(
                "target path is a directory".into(),
            ));
        }

        let total_bytes = metadata.len();
        let mut file = std::fs::File::open(&path)?;
        let mut blake3_hasher = blake3::Hasher::new();
        let mut sha256_hasher = sha2::Sha256::new();
        let mut sha512_hasher = sha2::Sha512::new();
        let mut buffer = vec![0_u8; 2 * 1024 * 1024];
        let mut processed = 0u64;
        let mut last_reported = 0u64;

        loop {
            if cancel.load(Ordering::Relaxed) {
                return Err(DownloadError::Canceled);
            }
            let read = file.read(&mut buffer)?;
            if read == 0 {
                break;
            }
            let chunk = &buffer[..read];
            blake3_hasher.update(chunk);
            sha256_hasher.update(chunk);
            sha512_hasher.update(chunk);
            processed += read as u64;

            if processed.saturating_sub(last_reported) >= 4 * 1024 * 1024
                || (total_bytes > 0 && processed >= total_bytes)
            {
                on_progress(processed, total_bytes);
                last_reported = processed;
            }
        }

        if total_bytes == 0 || last_reported < total_bytes {
            on_progress(processed, total_bytes);
        }

        Ok(MultiChecksumDigests {
            blake3: blake3_hasher.finalize().to_hex().to_string(),
            sha256: hex_lower(&sha256_hasher.finalize()),
            sha512: hex_lower(&sha512_hasher.finalize()),
            total_bytes: processed,
        })
    })
    .await
    .map_err(|error| DownloadError::Internal(format!("checksum computation failed: {error}")))?
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Canonical NIST/BLAKE3 digests of `b"abc"`.
    const ABC_BLAKE3: &str = "6437b3ac38465133ffb63b75273a8db548c558465d79db03fd359c6cd5bd9d85";
    const ABC_SHA256: &str = "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad";
    const ABC_SHA512: &str = "ddaf35a193617abacc417349ae20413112e6fa4e89a97ea20a9eeee64b55d39a\
                             2192992a274fc1a836ba3c23a3feebbd454d4423643ce80e2a9ac94fa54ca49f";

    #[test]
    fn hash_slices_matches_known_vectors() {
        let slices: &[&[u8]] = &[b"a", b"bc"];
        assert_eq!(hash_slices(ChecksumMode::Blake3, slices), ABC_BLAKE3);
        assert_eq!(hash_slices(ChecksumMode::Sha256, slices), ABC_SHA256);
        assert_eq!(hash_slices(ChecksumMode::Sha512, slices), ABC_SHA512);
    }

    #[test]
    fn hasher_matches_hash_slices() {
        for (mode, expected) in [
            (ChecksumMode::Blake3, ABC_BLAKE3),
            (ChecksumMode::Sha256, ABC_SHA256),
            (ChecksumMode::Sha512, ABC_SHA512),
        ] {
            let mut hasher = ChecksumHasher::new(mode).expect("hasher");
            hasher.update(b"a");
            hasher.update(b"bc");
            assert_eq!(hasher.finalize(), expected, "mode {mode:?}");
        }
    }

    #[test]
    fn digest_lengths_are_stable() {
        let slices: &[&[u8]] = &[b"abc"];
        assert_eq!(hash_slices(ChecksumMode::Blake3, slices).len(), 64);
        assert_eq!(hash_slices(ChecksumMode::Sha256, slices).len(), 64);
        assert_eq!(hash_slices(ChecksumMode::Sha512, slices).len(), 128);
    }

    #[test]
    fn none_mode_is_not_a_hasher() {
        assert!(ChecksumHasher::new(ChecksumMode::None).is_err());
        assert!(hash_slices(ChecksumMode::None, &[b"abc"]).is_empty());
    }

    #[tokio::test]
    async fn multi_checksum_matches_known_vectors() {
        let dir = tempfile::tempdir().expect("tempdir");
        let file_path = dir.path().join("sample.bin");
        std::fs::write(&file_path, b"abc").expect("write sample");

        let cancel = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
        let digests = calculate_multi_checksum_with_progress(file_path, cancel, |_, _| {})
            .await
            .expect("multi checksum");

        assert_eq!(digests.blake3, ABC_BLAKE3);
        assert_eq!(digests.sha256, ABC_SHA256);
        assert_eq!(digests.sha512, ABC_SHA512);
        assert_eq!(digests.total_bytes, 3);
    }

    #[tokio::test]
    async fn multi_checksum_honors_cancellation() {
        let dir = tempfile::tempdir().expect("tempdir");
        let file_path = dir.path().join("cancel.bin");
        std::fs::write(&file_path, b"abc").expect("write sample");

        let cancel = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(true));
        let err = calculate_multi_checksum_with_progress(file_path, cancel, |_, _| {})
            .await
            .expect_err("canceled");

        assert!(matches!(err, DownloadError::Canceled));
    }

    #[tokio::test]
    async fn multi_checksum_rejects_directory() {
        let dir = tempfile::tempdir().expect("tempdir");
        let cancel = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
        let err =
            calculate_multi_checksum_with_progress(dir.path().to_path_buf(), cancel, |_, _| {})
                .await
                .expect_err("directory rejected");

        assert!(matches!(err, DownloadError::InvalidRequest(_)));
    }
}
