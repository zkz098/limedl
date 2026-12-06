use std::collections::HashMap;
use std::ffi::{CStr, c_void};
use std::path::Path;

use crate::types::DiskType;

#[allow(non_camel_case_types)]
type io_object_t = u32;
#[allow(non_camel_case_types)]
type io_iterator_t = io_object_t;
#[allow(non_camel_case_types)]
type io_registry_entry_t = io_object_t;
#[allow(non_camel_case_types)]
type kern_return_t = i32;
type CFStringRef = *const c_void;
type CFBooleanRef = *const c_void;
type CFMutableDictionaryRef = *const c_void;
type CFTypeRef = *const c_void;
type CFAllocatorRef = *const c_void;

const MNT_NOWAIT: libc::c_int = 2;

#[allow(clippy::duplicated_attributes)]
#[link(name = "CoreFoundation", kind = "framework")]
#[link(name = "IOKit", kind = "framework")]
unsafe extern "C" {
    fn IOServiceMatching(name: *const i8) -> CFMutableDictionaryRef;
    fn IOServiceGetMatchingServices(
        mainPort: u32,
        matching: CFMutableDictionaryRef,
        existing: *mut io_iterator_t,
    ) -> kern_return_t;
    fn IOIteratorNext(iterator: io_iterator_t) -> io_object_t;
    fn IOObjectRelease(object: io_object_t) -> kern_return_t;
    fn IORegistryEntryCreateCFProperty(
        entry: io_registry_entry_t,
        key: CFStringRef,
        allocator: CFAllocatorRef,
        options: u32,
    ) -> CFTypeRef;
    fn IORegistryEntryGetParentEntry(
        entry: io_registry_entry_t,
        plane: *const i8,
        parent: *mut io_registry_entry_t,
    ) -> kern_return_t;
    fn CFStringCreateWithCString(
        alloc: CFAllocatorRef,
        cStr: *const i8,
        encoding: u32,
    ) -> CFStringRef;
    fn CFStringGetCString(
        theString: CFStringRef,
        buffer: *mut i8,
        bufferSize: i64,
        encoding: u32,
    ) -> u8;
    fn CFRelease(cf: CFTypeRef);
    fn CFBooleanGetValue(boolean: CFBooleanRef) -> u8;
    fn CFGetTypeID(cf: CFTypeRef) -> usize;
    fn CFBooleanGetTypeID() -> usize;
    fn getfsstat(buf: *mut libc::statfs, bufsize: libc::c_int, mode: libc::c_int) -> libc::c_int;
}

fn make_cfstr(s: &str) -> Option<CFStringRef> {
    let c = std::ffi::CString::new(s).ok()?;
    let cf = unsafe { CFStringCreateWithCString(std::ptr::null(), c.as_ptr(), 0x0800_0100) };
    if cf.is_null() { None } else { Some(cf) }
}

unsafe fn cfbool_value(cf: CFTypeRef) -> Option<bool> {
    if cf.is_null() {
        return None;
    }
    if unsafe { CFGetTypeID(cf) != CFBooleanGetTypeID() } {
        unsafe { CFRelease(cf) };
        return None;
    }
    let v = unsafe { CFBooleanGetValue(cf as CFBooleanRef) } != 0;
    unsafe { CFRelease(cf) };
    Some(v)
}

/// Read a CFString into a Rust String.
unsafe fn cfstring_to_string(cf: CFStringRef) -> Option<String> {
    if cf.is_null() {
        return None;
    }
    let mut buf = vec![0i8; 256];
    if unsafe { CFStringGetCString(cf, buf.as_mut_ptr(), buf.len() as i64, 0x0800_0100) } != 0 {
        let cstr = unsafe { CStr::from_ptr(buf.as_ptr()) };
        Some(cstr.to_string_lossy().to_string())
    } else {
        None
    }
}

/// `statfs` for the path; `None` when the path cannot be canonicalized or
/// the syscall fails.
fn statfs_for(path: &Path) -> Option<libc::statfs> {
    let abs_path = std::fs::canonicalize(path).ok()?;
    let path_c = std::ffi::CString::new(abs_path.to_string_lossy().as_bytes()).ok()?;
    let mut fsbuf: libc::statfs = unsafe { std::mem::zeroed() };
    if unsafe { libc::statfs(path_c.as_ptr(), &mut fsbuf) } != 0 {
        return None;
    }
    Some(fsbuf)
}

/// BSD device name (for example `disk1s2`) backing the mount, if any.
fn mounted_bsd_name(fsbuf: &libc::statfs) -> Option<String> {
    let mntfrom = unsafe { CStr::from_ptr(fsbuf.f_mntfromname.as_ptr()) };
    let dev_path_str = mntfrom.to_string_lossy();
    Path::new(dev_path_str.as_ref())
        .file_name()
        .map(|n| n.to_string_lossy().to_string())
}

pub fn detect_disk_type(path: &Path) -> DiskType {
    // 1. Get the BSD device name via statfs
    let Some(fsbuf) = statfs_for(path) else {
        return DiskType::Ssd;
    };

    // A network mount has no IOKit media of its own: the "Rotational" probe
    // below would either find nothing or describe unrelated hardware, so
    // classify the mount by its filesystem type instead.
    let fstype = unsafe { CStr::from_ptr(fsbuf.f_fstypename.as_ptr()) };
    if crate::file_ops::is_network_filesystem(&fstype.to_string_lossy()) {
        return DiskType::Network;
    }

    let Some(bsd_full) = mounted_bsd_name(&fsbuf) else {
        return DiskType::Ssd;
    };
    let target_disk = super::base_disk_name(&bsd_full);

    // 2. Query IOKit IOMedia for this specific disk
    disk_type_via_iokit(target_disk)
}

/// Query IOKit `IOMedia` entries for `target_disk` and report the first
/// `Rotational` property found while walking up to the storage driver.
fn disk_type_via_iokit(target_disk: &str) -> DiskType {
    let matching = unsafe { IOServiceMatching(c"IOMedia".as_ptr()) };
    if matching.is_null() {
        return DiskType::Ssd;
    }

    let mut iter: io_iterator_t = 0;
    let kr = unsafe { IOServiceGetMatchingServices(0, matching, &mut iter) };
    if kr != 0 {
        return DiskType::Ssd;
    }

    let mut result = DiskType::Ssd;
    let Some(bsd_name_key) = make_cfstr("BSD Name") else {
        unsafe { IOObjectRelease(iter) };
        return DiskType::Ssd;
    };

    loop {
        let entry = unsafe { IOIteratorNext(iter) };
        if entry == 0 {
            break;
        }

        if !iomedia_matches_disk(entry, bsd_name_key, target_disk) {
            unsafe { IOObjectRelease(entry) };
            continue;
        }

        let is_rotational = rotational_of_entry(entry);
        unsafe { IOObjectRelease(entry) };
        let Some(is_rotational) = is_rotational else {
            break;
        };
        result = if is_rotational {
            DiskType::Hdd
        } else {
            DiskType::Ssd
        };

        if result != DiskType::Ssd {
            break;
        }
    }

    unsafe {
        CFRelease(bsd_name_key as CFTypeRef);
        IOObjectRelease(iter);
    }
    result
}

/// Read the `BSD Name` string property of an `IOMedia` registry entry.
fn bsd_name_of_entry(entry: io_registry_entry_t, bsd_name_key: CFStringRef) -> Option<String> {
    let bsd_prop =
        unsafe { IORegistryEntryCreateCFProperty(entry, bsd_name_key, std::ptr::null(), 0) };
    if bsd_prop.is_null() {
        return None;
    }
    let name = unsafe { cfstring_to_string(bsd_prop as CFStringRef) };
    unsafe { CFRelease(bsd_prop) };
    name
}

/// Whether an `IOMedia` entry's `BSD Name` belongs to `target_disk`.
fn iomedia_matches_disk(
    entry: io_registry_entry_t,
    bsd_name_key: CFStringRef,
    target_disk: &str,
) -> bool {
    bsd_name_of_entry(entry, bsd_name_key)
        .is_some_and(|name| super::base_disk_name(&name) == target_disk)
}

/// Walk up from `entry` looking for the `Rotational` property.
fn rotational_of_entry(entry: io_registry_entry_t) -> Option<bool> {
    let mut current = entry;
    let plane = c"IOService".as_ptr();
    let rot_key = make_cfstr("Rotational")?;
    let mut result = None;

    for depth in 0..8 {
        let prop =
            unsafe { IORegistryEntryCreateCFProperty(current, rot_key, std::ptr::null(), 0) };

        if !prop.is_null()
            && let Some(is_rotational) = unsafe { cfbool_value(prop) }
        {
            result = Some(is_rotational);
            if depth > 0 {
                unsafe { IOObjectRelease(current) };
            }
            break;
        }

        let mut parent: io_registry_entry_t = 0;
        let kr = unsafe { IORegistryEntryGetParentEntry(current, plane, &mut parent) };
        if depth > 0 {
            unsafe { IOObjectRelease(current) };
        }
        if kr != 0 || parent == 0 {
            break;
        }
        current = parent;
    }

    unsafe { CFRelease(rot_key as CFTypeRef) };
    result
}

/// Enumerate every `IOMedia` entry via IOKit and map each base disk name (such as
/// `disk0`, `disk2`) to its detected medium (`Ssd` / `Hdd`).
fn enumerate_iokit_disks() -> HashMap<String, DiskType> {
    let mut result = HashMap::new();
    let matching = unsafe { IOServiceMatching(c"IOMedia".as_ptr()) };
    if matching.is_null() {
        return result;
    }

    let mut iter: io_iterator_t = 0;
    let kr = unsafe { IOServiceGetMatchingServices(0, matching, &mut iter) };
    if kr != 0 {
        return result;
    }

    let Some(bsd_name_key) = make_cfstr("BSD Name") else {
        unsafe { IOObjectRelease(iter) };
        return result;
    };

    loop {
        let entry = unsafe { IOIteratorNext(iter) };
        if entry == 0 {
            break;
        }

        if let Some(bsd_name) = bsd_name_of_entry(entry, bsd_name_key)
            && let Some(is_rotational) = rotational_of_entry(entry)
        {
            let media = if is_rotational {
                DiskType::Hdd
            } else {
                DiskType::Ssd
            };
            super::record_disk_media(&mut result, super::base_disk_name(&bsd_name), media);
        }
        unsafe { IOObjectRelease(entry) };
    }

    unsafe {
        CFRelease(bsd_name_key as CFTypeRef);
        IOObjectRelease(iter);
    }
    result
}

/// Enumerate mounted network filesystems via `getfsstat(MNT_NOWAIT)`.
fn enumerate_network_mounts() -> Vec<String> {
    let count = unsafe { getfsstat(std::ptr::null_mut(), 0, MNT_NOWAIT) };
    if count <= 0 {
        return Vec::new();
    }

    let mut bufs: Vec<libc::statfs> = vec![unsafe { std::mem::zeroed() }; count as usize];
    let bufsize = match libc::c_int::try_from(bufs.len() * std::mem::size_of::<libc::statfs>()) {
        Ok(sz) => sz,
        Err(_) => return Vec::new(),
    };
    let actual = unsafe { getfsstat(bufs.as_mut_ptr(), bufsize, MNT_NOWAIT) };
    if actual <= 0 {
        return Vec::new();
    }

    bufs.truncate((actual as usize).min(bufs.len()));
    let mut mounts = Vec::new();
    for fs in &bufs {
        let fstype = unsafe { CStr::from_ptr(fs.f_fstypename.as_ptr()) }.to_string_lossy();
        if crate::file_ops::is_network_filesystem(&fstype) {
            let mount_point = unsafe { CStr::from_ptr(fs.f_mntonname.as_ptr()) }
                .to_string_lossy()
                .into_owned();
            if !mount_point.is_empty() {
                mounts.push(mount_point);
            }
        }
    }
    mounts
}

pub fn detect_all_disk_types() -> HashMap<String, DiskType> {
    let mut result = enumerate_iokit_disks();
    for mount_point in enumerate_network_mounts() {
        result.insert(mount_point, DiskType::Network);
    }
    if result.is_empty() {
        result.insert("root".to_string(), detect_disk_type(Path::new("/")));
    }
    result
}
