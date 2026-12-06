//! System protocol association for limedl (`magnet:?` and `limedl://`).
//!
//! - **Windows**: writes `HKEY_CURRENT_USER\Software\Classes\{magnet,limedl}`
//!   (no UAC elevation required).
//! - **Linux**: installs a user-local XDG desktop entry under
//!   `$XDG_DATA_HOME/applications/limedl-native.desktop` (falling back to
//!   `~/.local/share/applications/`) and invokes `xdg-mime default` on a
//!   best-effort basis.
//! - **macOS**: URL schemes (`magnet`, `limedl`) are declared declaratively in
//!   the bundle's `Contents/Info.plist` (`CFBundleURLTypes`) and registered by
//!   LaunchServices when the `.app` bundle is launched.

#[cfg(windows)]
const MAGNET_KEY: &str = r"Software\Classes\magnet";
#[cfg(windows)]
const LIMEDL_KEY: &str = r"Software\Classes\limedl";

#[cfg(target_os = "linux")]
const LINUX_DESKTOP_FILE: &str = "limedl-native.desktop";

#[cfg(target_os = "linux")]
fn xdg_data_home() -> Option<std::path::PathBuf> {
    if let Ok(dir) = std::env::var("XDG_DATA_HOME")
        && !dir.trim().is_empty()
    {
        return Some(std::path::PathBuf::from(dir));
    }
    std::env::var("HOME")
        .ok()
        .filter(|h| !h.trim().is_empty())
        .map(|h| std::path::PathBuf::from(h).join(".local/share"))
}

#[cfg(target_os = "linux")]
fn linux_desktop_entry_contents(exe_path: &std::path::Path) -> String {
    let exe = exe_path.to_string_lossy();
    format!(
        "[Desktop Entry]\n\
Type=Application\n\
Name=limedl\n\
Exec=\"{exe}\" %U\n\
Icon=limedl-native\n\
Terminal=false\n\
NoDisplay=true\n\
Categories=Network;FileTransfer;P2P;\n\
MimeType=x-scheme-handler/magnet;x-scheme-handler/limedl;application/x-bittorrent;\n"
    )
}

#[cfg(target_os = "linux")]
fn is_linux_magnet_registered_in(data_dir: &std::path::Path, exe_path: &std::path::Path) -> bool {
    let desktop_path = data_dir.join("applications").join(LINUX_DESKTOP_FILE);
    let Ok(contents) = std::fs::read_to_string(desktop_path) else {
        return false;
    };
    let exe_str = exe_path.to_string_lossy();
    contents.contains(&*exe_str) && contents.contains("x-scheme-handler/magnet")
}

#[cfg(target_os = "linux")]
fn register_linux_protocols_in(
    data_dir: &std::path::Path,
    exe_path: &std::path::Path,
    run_xdg_mime: bool,
) -> anyhow::Result<()> {
    let apps_dir = data_dir.join("applications");
    std::fs::create_dir_all(&apps_dir)?;
    let desktop_path = apps_dir.join(LINUX_DESKTOP_FILE);
    let desired = linux_desktop_entry_contents(exe_path);

    let needs_write = std::fs::read_to_string(&desktop_path)
        .map(|existing| existing != desired)
        .unwrap_or(true);
    if needs_write {
        std::fs::write(&desktop_path, desired)?;
    }

    if run_xdg_mime {
        match std::process::Command::new("xdg-mime")
            .args([
                "default",
                LINUX_DESKTOP_FILE,
                "x-scheme-handler/magnet",
                "x-scheme-handler/limedl",
            ])
            .output()
        {
            Ok(out) if !out.status.success() => {
                let stderr = String::from_utf8_lossy(&out.stderr);
                tracing::debug!("xdg-mime returned {}: {}", out.status, stderr.trim());
            }
            Err(err) => {
                tracing::debug!("xdg-mime unavailable for protocol association: {err}");
            }
            Ok(_) => {}
        }
    }

    Ok(())
}

#[cfg(target_os = "linux")]
fn unregister_linux_protocols_in(data_dir: &std::path::Path) -> anyhow::Result<()> {
    let desktop_path = data_dir.join("applications").join(LINUX_DESKTOP_FILE);
    if desktop_path.exists() {
        std::fs::remove_file(desktop_path)?;
    }
    Ok(())
}

#[cfg(target_os = "macos")]
fn macos_bundle_info_plist_path() -> Option<std::path::PathBuf> {
    let exe = std::env::current_exe().ok()?;
    let macos_dir = exe.parent()?;
    if macos_dir.file_name()?.to_str()? != "MacOS" {
        return None;
    }
    let contents_dir = macos_dir.parent()?;
    let plist = contents_dir.join("Info.plist");
    plist.is_file().then_some(plist)
}

/// Check if the `magnet:` protocol is registered to the current limedl executable.
#[allow(dead_code)]
pub fn is_magnet_registered() -> bool {
    #[cfg(windows)]
    {
        if let Ok(key) =
            windows_registry::CURRENT_USER.open(format!(r"{MAGNET_KEY}\shell\open\command"))
            && let Ok(cmd) = key.get_string("")
            && let Ok(current_exe) = std::env::current_exe()
        {
            let exe_str = current_exe.to_string_lossy();
            return cmd.contains(&*exe_str);
        }
        false
    }
    #[cfg(target_os = "linux")]
    {
        if let Some(data_dir) = xdg_data_home()
            && let Ok(current_exe) = std::env::current_exe()
        {
            return is_linux_magnet_registered_in(&data_dir, &current_exe);
        }
        false
    }
    #[cfg(target_os = "macos")]
    {
        if let Some(plist_path) = macos_bundle_info_plist_path()
            && let Ok(plist) = std::fs::read_to_string(plist_path)
        {
            return plist.contains("<string>magnet</string>")
                && plist.contains("<string>limedl</string>");
        }
        false
    }
    #[cfg(not(any(windows, target_os = "linux", target_os = "macos")))]
    {
        false
    }
}

/// Register `magnet:` and `limedl:` protocol schemes to the current executable.
pub fn register_protocols() -> anyhow::Result<()> {
    #[cfg(windows)]
    {
        let current_exe = std::env::current_exe()?;
        let exe_path = current_exe.to_string_lossy();
        let cmd = format!("\"{exe_path}\" \"%1\"");

        let hkcu = windows_registry::CURRENT_USER;

        // 1. magnet:? protocol
        let magnet_key = hkcu.create(MAGNET_KEY)?;
        magnet_key.set_string("", "URL:BitTorrent Magnet Link")?;
        magnet_key.set_string("URL Protocol", "")?;
        let cmd_key = hkcu.create(format!(r"{MAGNET_KEY}\shell\open\command"))?;
        cmd_key.set_string("", &cmd)?;

        // 2. limedl:// deep link
        let limedl_key = hkcu.create(LIMEDL_KEY)?;
        limedl_key.set_string("", "URL:limedl Protocol")?;
        limedl_key.set_string("URL Protocol", "")?;
        let limedl_cmd_key = hkcu.create(format!(r"{LIMEDL_KEY}\shell\open\command"))?;
        limedl_cmd_key.set_string("", &cmd)?;

        tracing::info!("系统协议关联已成功注册 (magnet:, limedl:)");
        Ok(())
    }
    #[cfg(target_os = "linux")]
    {
        let Some(data_dir) = xdg_data_home() else {
            tracing::debug!("XDG_DATA_HOME/HOME unavailable; skipping Linux protocol registration");
            return Ok(());
        };
        let current_exe = std::env::current_exe()?;
        register_linux_protocols_in(&data_dir, &current_exe, true)?;
        tracing::info!("Linux XDG 协议关联已更新 (magnet:, limedl:)");
        Ok(())
    }
    #[cfg(target_os = "macos")]
    {
        if is_magnet_registered() {
            tracing::debug!("macOS app bundle Info.plist declares magnet:/limedl: schemes");
        } else {
            tracing::debug!(
                "macOS protocol association requires launching from a packaged .app bundle"
            );
        }
        Ok(())
    }
    #[cfg(not(any(windows, target_os = "linux", target_os = "macos")))]
    {
        Ok(())
    }
}

/// Remove `magnet:` and `limedl:` protocol schemes from user registry.
#[allow(dead_code)]
pub fn unregister_protocols() -> anyhow::Result<()> {
    #[cfg(windows)]
    {
        let hkcu = windows_registry::CURRENT_USER;
        let _ = hkcu.remove_tree(MAGNET_KEY);
        let _ = hkcu.remove_tree(LIMEDL_KEY);
        tracing::info!("系统协议关联已移除");
        Ok(())
    }
    #[cfg(target_os = "linux")]
    {
        if let Some(data_dir) = xdg_data_home() {
            unregister_linux_protocols_in(&data_dir)?;
            tracing::info!("Linux XDG 协议关联已移除");
        }
        Ok(())
    }
    #[cfg(not(any(windows, target_os = "linux")))]
    {
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_protocol_api_compiles() {
        // Just verify functions can be invoked without panic
        let _ = is_magnet_registered();
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn linux_xdg_protocol_registration_roundtrip() {
        let dir = tempfile::tempdir().unwrap();
        let exe = std::path::Path::new("/opt/limedl/limedl-native");

        assert!(!is_linux_magnet_registered_in(dir.path(), exe));

        register_linux_protocols_in(dir.path(), exe, false).unwrap();
        assert!(is_linux_magnet_registered_in(dir.path(), exe));

        let desktop_file = dir.path().join("applications").join(LINUX_DESKTOP_FILE);
        let content = std::fs::read_to_string(&desktop_file).unwrap();
        assert!(content.contains("x-scheme-handler/magnet"));
        assert!(content.contains("x-scheme-handler/limedl"));
        assert!(content.contains("/opt/limedl/limedl-native"));

        unregister_linux_protocols_in(dir.path()).unwrap();
        assert!(!desktop_file.exists());
        assert!(!is_linux_magnet_registered_in(dir.path(), exe));
    }
}
