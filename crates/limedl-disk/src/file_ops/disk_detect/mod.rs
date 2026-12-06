// ── Disk Detection ────────────────────────────────────

#[cfg(any(target_os = "macos", test))]
use std::collections::HashMap;

#[cfg(any(target_os = "macos", test))]
use crate::types::DiskType;

#[cfg(windows)]
#[path = "win.rs"]
mod imp;
#[cfg(windows)]
mod win_wsl;

#[cfg(target_os = "linux")]
#[path = "linux.rs"]
mod imp;

#[cfg(target_os = "macos")]
#[path = "macos.rs"]
mod imp;

#[cfg(not(any(windows, target_os = "linux", target_os = "macos")))]
#[path = "other.rs"]
mod imp;

pub use imp::detect_all_disk_types;
pub use imp::detect_disk_type;

/// Extract the base disk name from a BSD device name (`"disk1s2"` → `"disk1"`,
/// `"disk3s1s1"` → `"disk3"`, `"disk0"` → `"disk0"`).
#[cfg(any(target_os = "macos", test))]
pub(super) fn base_disk_name(bsd: &str) -> &str {
    if let Some(rest) = bsd.strip_prefix("disk") {
        let digits = rest.split('s').next().unwrap_or("");
        if !digits.is_empty() && digits.bytes().all(|b| b.is_ascii_digit()) {
            return &bsd[..4 + digits.len()];
        }
    }
    bsd
}

/// Merge a detected disk medium into the map while preserving `DiskType::Hdd`
/// if any partition/slice on the same base disk reports rotational hardware.
#[cfg(any(target_os = "macos", test))]
pub(super) fn record_disk_media(
    map: &mut HashMap<String, DiskType>,
    disk_name: &str,
    media: DiskType,
) {
    if disk_name.is_empty() {
        return;
    }
    if matches!(map.get(disk_name), Some(DiskType::Hdd)) && media != DiskType::Network {
        return;
    }
    map.insert(disk_name.to_string(), media);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn base_disk_name_strips_slice_and_apfs_volume_suffixes() {
        assert_eq!(base_disk_name("disk0"), "disk0");
        assert_eq!(base_disk_name("disk1s2"), "disk1");
        assert_eq!(base_disk_name("disk10s2"), "disk10");
        assert_eq!(base_disk_name("disk3s1s1"), "disk3");
        assert_eq!(base_disk_name("custom"), "custom");
    }

    #[test]
    fn record_disk_media_preserves_hdd_over_ssd() {
        let mut map = HashMap::new();
        record_disk_media(&mut map, "disk2", DiskType::Ssd);
        assert_eq!(map.get("disk2"), Some(&DiskType::Ssd));

        record_disk_media(&mut map, "disk2", DiskType::Hdd);
        assert_eq!(map.get("disk2"), Some(&DiskType::Hdd));

        record_disk_media(&mut map, "disk2", DiskType::Ssd);
        assert_eq!(
            map.get("disk2"),
            Some(&DiskType::Hdd),
            "subsequent Ssd slice on the same disk must not downgrade Hdd"
        );
    }
}
