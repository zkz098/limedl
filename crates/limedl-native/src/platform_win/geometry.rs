use parking_lot::Mutex;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};

#[cfg(windows)]
use windows::Win32::Foundation::{HWND, POINT, RECT};
#[cfg(windows)]
use windows::Win32::Graphics::Gdi::{
    GetMonitorInfoW, MONITOR_DEFAULTTONULL, MONITOR_DEFAULTTOPRIMARY, MONITORINFO, MonitorFromRect,
    MonitorFromWindow,
};
#[cfg(windows)]
use windows::Win32::UI::WindowsAndMessaging::{
    GetWindowPlacement, GetWindowRect, IsIconic, IsZoomed, SW_HIDE, SW_SHOWMAXIMIZED,
    SW_SHOWNORMAL, SWP_NOACTIVATE, SWP_NOSIZE, SWP_NOZORDER, SetWindowPlacement, SetWindowPos,
    WINDOWPLACEMENT, WINDOWPLACEMENT_FLAGS, WPF_RESTORETOMAXIMIZED,
};

/// Persisted window geometry (position, size, maximized status), in physical
/// pixels — the same unit Slint reports from `Window::position`/`Window::size`
/// and Win32 from `GetWindowPlacement`.
///
/// Physical pixels are *not* stable across display scalings, so the rect also
/// carries the scale factor it was captured at: a 1200x660 window saved at 100%
/// is only 800x440 *logical* pixels at 150%, which is under the layout minimum
/// and clips the UI. [`WindowGeometry::rescaled_to`] converts it back before it
/// is handed to `SetWindowPlacement`.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct WindowGeometry {
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
    pub is_maximized: bool,
    /// Device-pixel ratio at capture time (`1.0` = 96 dpi / 100%).
    ///
    /// Files written before this field existed deserialize as `1.0`, which is
    /// what they were captured at on the overwhelmingly common 100% desktop.
    #[serde(default = "default_scale")]
    pub scale: f32,
}

fn default_scale() -> f32 {
    1.0
}

impl WindowGeometry {
    /// Re-express this rect at `target_scale`, preserving its *logical* size.
    ///
    /// The position is deliberately left alone: it is a physical screen
    /// coordinate owned by the window manager, whereas the *size* is what a DPI
    /// change has to keep constant.
    pub fn rescaled_to(&self, target_scale: f32) -> WindowGeometry {
        let from = sane_scale(self.scale);
        let to = sane_scale(target_scale);
        // Logical -> physical at the new ratio, rounded to whole pixels (125%
        // and 175% land on fractional values otherwise).
        let width = (self.width as f32 / from * to).round();
        let height = (self.height as f32 / from * to).round();
        WindowGeometry {
            x: self.x,
            y: self.y,
            width: width.max(1.0) as u32,
            height: height.max(1.0) as u32,
            is_maximized: self.is_maximized,
            scale: to,
        }
    }
}

/// Upper bound for a plausible saved window coordinate.
///
/// Non-Windows platforms cannot enumerate monitors through Slint, so an
/// off-screen-rect check like the Win32 `MonitorFromRect` one is unavailable.
/// Instead a saved position is rejected as stale when it falls outside this
/// bound: no real multi-monitor layout (up to a 6K/8K display chain) reaches
/// ±20k physical pixels, while a window that lived on a since-disconnected
/// monitor keeps its old virtual-desktop coordinates and does.
#[cfg(not(windows))]
const MAX_PLAUSIBLE_COORD: i32 = 20_000;

/// Sanity floor for a persisted rect, in physical pixels. This is *not* the
/// layout minimum: the UI needs [`MIN_LOGICAL_WIDTH`] x [`MIN_LOGICAL_HEIGHT`]
/// *logical* pixels, which `physical_min_size` converts with the current scale
/// factor. This floor only rejects a corrupt/zeroed `window_state.json` (and a
/// capture taken while the window was created at a degenerate size).
pub(super) const MIN_WINDOW_WIDTH: u32 = 600;
pub(super) const MIN_WINDOW_HEIGHT: u32 = 400;

/// The layout's design minimum, in logical pixels — mirrors `min-width`/
/// `min-height` in `ui/appwindow.slint`. The platform layer cannot see the
/// generated component, so the two are kept in sync by hand.
///
/// Restoring a window below this clips its right/bottom edge: the toolbar loses
/// its last action and the table/dialog footers slide out of the client area.
pub const MIN_LOGICAL_WIDTH: f32 = 860.0;
pub const MIN_LOGICAL_HEIGHT: f32 = 560.0;

/// A device-pixel ratio is only meaningful when it is finite and positive; the
/// testing backend can report `0.0` while no native window exists.
fn sane_scale(scale: f32) -> f32 {
    if scale.is_finite() && scale > 0.0 {
        scale
    } else {
        1.0
    }
}

/// [`MIN_LOGICAL_WIDTH`]/[`MIN_LOGICAL_HEIGHT`] in physical pixels at `scale`.
fn physical_min_size(scale: f32) -> (u32, u32) {
    let scale = sane_scale(scale);
    (
        (MIN_LOGICAL_WIDTH * scale).ceil() as u32,
        (MIN_LOGICAL_HEIGHT * scale).ceil() as u32,
    )
}

/// Raise a too-small dimension to the minimum, but never past what the monitor
/// can actually show.
///
/// The work area stays the authority. On a 1366x768 desktop at 150% it is
/// 1366x728 *physical* pixels while the 560 *logical* px minimum is 840 physical
/// — the minimum cannot be satisfied there. `ui_sync::apply_window_min_size`
/// lowers the `.slint` minimum for exactly that case, so the window shrinks to
/// fit instead of hanging off the bottom of the screen.
fn fit_dimension(current: u32, minimum: u32, available: u32) -> u32 {
    if minimum <= available {
        current.max(minimum).min(available)
    } else {
        current.min(available)
    }
}

pub const WINDOW_STATE_FILE: &str = "window_state.json";
static BASE_DIR: Mutex<Option<PathBuf>> = Mutex::new(None);
static LAST_SAVED_GEOMETRY: Mutex<Option<WindowGeometry>> = Mutex::new(None);
/// Last device-pixel ratio read from a real Slint window.
///
/// The Win32 subclass (`WM_SIZE` / `WM_EXITSIZEMOVE`) only has an `HWND` and
/// cannot ask Slint for a scale factor, so it reads this instead. It stays
/// `None` until a window-bearing path has recorded a value; a save is skipped
/// while it is unknown rather than persisting a rect with a guessed scale.
#[cfg(windows)]
static LAST_SCALE_FACTOR: Mutex<Option<f32>> = Mutex::new(None);

/// Configure base directory for persisting window geometry.
pub fn set_base_dir(dir: PathBuf) {
    *BASE_DIR.lock() = Some(dir);
}

/// Get configured base directory for persisting window geometry.
pub fn get_base_dir() -> Option<PathBuf> {
    BASE_DIR.lock().clone()
}

/// Read the window's device-pixel ratio and remember it for the HWND-only paths.
///
/// Windows-only: the non-Windows save path has the Slint window available and
/// asks for the scale factor directly, so nothing there needs the cache (and an
/// unused static would trip `-D warnings` on those targets).
#[cfg(windows)]
fn remember_scale(window: &slint::Window) -> f32 {
    let scale = sane_scale(window.scale_factor());
    *LAST_SCALE_FACTOR.lock() = Some(scale);
    scale
}

/// Last remembered device-pixel ratio, if a real window has been seen yet.
#[cfg(windows)]
fn known_scale() -> Option<f32> {
    *LAST_SCALE_FACTOR.lock()
}

/// Load saved window geometry from disk.
pub fn load_window_geometry(base_dir: &Path) -> Option<WindowGeometry> {
    let path = base_dir.join(WINDOW_STATE_FILE);
    let data = std::fs::read_to_string(path).ok()?;
    let geom: WindowGeometry = serde_json::from_str(&data).ok()?;
    if geom.width >= MIN_WINDOW_WIDTH && geom.height >= MIN_WINDOW_HEIGHT {
        Some(geom)
    } else {
        None
    }
}

/// Save window geometry to disk, skipping if unchanged.
pub fn save_window_geometry(base_dir: &Path, geom: &WindowGeometry) {
    let mut last = LAST_SAVED_GEOMETRY.lock();
    if last.as_ref() == Some(geom) {
        return;
    }
    let path = base_dir.join(WINDOW_STATE_FILE);
    if let Ok(json) = serde_json::to_string_pretty(geom) {
        let _ = std::fs::write(path, json);
        *last = Some(geom.clone());
    }
}

#[cfg(windows)]
pub(super) fn save_geometry_if_configured(hwnd: HWND) {
    let Some(base_dir) = BASE_DIR.lock().clone() else {
        return;
    };
    // No scale known yet means `WM_SIZE` fired while the window was still being
    // created: skip this save instead of writing a rect with a guessed scale
    // (the next one — and the close/quit path — carry the real value).
    let Some(scale) = known_scale() else {
        return;
    };
    if let Some(geom) = capture_window_geometry(hwnd, scale) {
        save_window_geometry(&base_dir, &geom);
    }
}

/// Capture normal (unmaximized) geometry and current maximized state.
///
/// `scale` is the device-pixel ratio the rect is being captured at; it is stored
/// with the rect so a later restore can convert back to logical pixels.
#[cfg(windows)]
pub fn capture_window_geometry(hwnd: HWND, scale: f32) -> Option<WindowGeometry> {
    let scale = sane_scale(scale);
    unsafe {
        let mut wp = WINDOWPLACEMENT {
            length: std::mem::size_of::<WINDOWPLACEMENT>() as u32,
            ..Default::default()
        };
        if GetWindowPlacement(hwnd, &mut wp).is_ok() {
            let is_maximized = if IsIconic(hwnd).as_bool() {
                wp.flags.contains(WPF_RESTORETOMAXIMIZED)
            } else {
                IsZoomed(hwnd).as_bool()
            };
            let rect = wp.rcNormalPosition;
            let width = (rect.right - rect.left).max(0) as u32;
            let height = (rect.bottom - rect.top).max(0) as u32;
            if width >= MIN_WINDOW_WIDTH && height >= MIN_WINDOW_HEIGHT {
                return Some(WindowGeometry {
                    x: rect.left,
                    y: rect.top,
                    width,
                    height,
                    is_maximized,
                    scale,
                });
            }
        }
        let mut rect = RECT::default();
        if GetWindowRect(hwnd, &mut rect).is_ok() {
            let width = (rect.right - rect.left).max(0) as u32;
            let height = (rect.bottom - rect.top).max(0) as u32;
            let is_maximized = IsZoomed(hwnd).as_bool();
            if width >= MIN_WINDOW_WIDTH && height >= MIN_WINDOW_HEIGHT {
                return Some(WindowGeometry {
                    x: rect.left,
                    y: rect.top,
                    width,
                    height,
                    is_maximized,
                    scale,
                });
            }
        }
        None
    }
}

/// Centers the window horizontally and vertically within the monitor's work area
/// (excluding taskbar), shrinking it to the area and raising it to the design
/// minimum where that still fits.
#[cfg(windows)]
pub fn center_window_on_monitor(hwnd: HWND, scale: f32) {
    unsafe {
        let hmonitor = MonitorFromWindow(hwnd, MONITOR_DEFAULTTOPRIMARY);
        let mut mi = MONITORINFO {
            cbSize: std::mem::size_of::<MONITORINFO>() as u32,
            ..Default::default()
        };
        if GetMonitorInfoW(hmonitor, &mut mi).as_bool() {
            let work = mi.rcWork;
            let mut rect = RECT::default();
            if GetWindowRect(hwnd, &mut rect).is_ok() {
                let current_w = (rect.right - rect.left).max(0) as u32;
                let current_h = (rect.bottom - rect.top).max(0) as u32;
                let work_w = (work.right - work.left).max(0) as u32;
                let work_h = (work.bottom - work.top).max(0) as u32;
                let (min_w, min_h) = physical_min_size(scale);
                let win_w = fit_dimension(current_w, min_w, work_w);
                let win_h = fit_dimension(current_h, min_h, work_h);
                let resize = win_w != current_w || win_h != current_h;
                let x = work.left + ((work_w - win_w) as i32 / 2).max(0);
                let y = work.top + ((work_h - win_h) as i32 / 2).max(0);
                let flags = if resize {
                    SWP_NOZORDER | SWP_NOACTIVATE
                } else {
                    SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE
                };
                let _ = SetWindowPos(hwnd, None, x, y, win_w as i32, win_h as i32, flags);
                tracing::info!(
                    "窗口已智能居中于显示器工作区: x={x}, y={y}, w={win_w}, h={win_h} (工作区 {work_w}x{work_h}, 缩放 {scale})"
                );
            }
        }
    }
}

/// Clamps a restored window geometry into a monitor's work area, preventing oversized
/// windows (e.g. saved on a 4K display and restored on a 1080p or 768p laptop display)
/// or windows whose title bars/edges hang outside the usable monitor bounds.
///
/// The rect is expected in the scaling it is going to be applied at (see
/// [`WindowGeometry::rescaled_to`]): the minimum it is raised to is
/// `MIN_LOGICAL_* x geom.scale`, which is what keeps a restored window from
/// landing below the layout's floor.
pub fn clamp_geometry_to_work_area(
    geom: &WindowGeometry,
    work_left: i32,
    work_top: i32,
    work_right: i32,
    work_bottom: i32,
) -> WindowGeometry {
    let work_w = (work_right - work_left).max(0) as u32;
    let work_h = (work_bottom - work_top).max(0) as u32;
    let (min_w, min_h) = physical_min_size(geom.scale);
    let width = fit_dimension(geom.width, min_w, work_w);
    let height = fit_dimension(geom.height, min_h, work_h);
    let max_x = (work_right - width as i32).max(work_left);
    let max_y = (work_bottom - height as i32).max(work_top);
    let x = geom.x.clamp(work_left, max_x);
    let y = geom.y.clamp(work_top, max_y);
    WindowGeometry {
        x,
        y,
        width,
        height,
        is_maximized: geom.is_maximized,
        scale: sane_scale(geom.scale),
    }
}

/// Work area of the monitor the window is on, in the *logical* pixels that the
/// `.slint` `min-width`/`min-height` are written in.
///
/// `None` while the native window does not exist yet (or the scale factor is
/// unusable), in which case the caller keeps the design minimum.
#[cfg(windows)]
pub fn logical_work_area(window: &slint::Window) -> Option<(f32, f32)> {
    let hwnd = win32_window_handle(window)?;
    let scale = sane_scale(window.scale_factor());
    unsafe {
        let hmonitor = MonitorFromWindow(hwnd, MONITOR_DEFAULTTOPRIMARY);
        let mut mi = MONITORINFO {
            cbSize: std::mem::size_of::<MONITORINFO>() as u32,
            ..Default::default()
        };
        if !GetMonitorInfoW(hmonitor, &mut mi).as_bool() {
            return None;
        }
        let width = (mi.rcWork.right - mi.rcWork.left).max(0) as f32;
        let height = (mi.rcWork.bottom - mi.rcWork.top).max(0) as f32;
        Some((width / scale, height / scale))
    }
}

/// Work area of the monitor the window is on, in *logical* pixels.
///
/// winit exposes the full monitor size rather than the work area, so this is the
/// conservative (larger) bound: it can only leave the minimum alone, never raise
/// it past what the desktop offers.
#[cfg(not(windows))]
pub fn logical_work_area(window: &slint::Window) -> Option<(f32, f32)> {
    let scale = sane_scale(window.scale_factor());
    let (monitors, preferred) = query_winit_monitors(window);
    let (left, top, right, bottom) = preferred.or_else(|| monitors.first().copied())?;
    let width = (right - left).max(0) as f32;
    let height = (bottom - top).max(0) as f32;
    Some((width / scale, height / scale))
}

/// Physical pixel monitor rectangle `(left, top, right, bottom)`.
#[cfg(any(not(windows), test))]
pub type MonitorRect = (i32, i32, i32, i32);

/// Return the monitor `(left, top, right, bottom)` rectangle whose area
/// intersects the saved window's titlebar probe (`min(w, 100) x min(h, 40)`),
/// or `None` if the saved window would sit off-screen across all monitors.
#[cfg(any(not(windows), test))]
pub fn find_matching_monitor_rect(
    geom: &WindowGeometry,
    monitors: &[MonitorRect],
) -> Option<MonitorRect> {
    let check_w = geom.width.min(100) as i32;
    let check_h = geom.height.min(40) as i32;
    let probe_left = geom.x;
    let probe_top = geom.y;
    let probe_right = geom.x.saturating_add(check_w);
    let probe_bottom = geom.y.saturating_add(check_h);

    monitors
        .iter()
        .copied()
        .find(|&(left, top, right, bottom)| {
            probe_left < right && probe_right > left && probe_top < bottom && probe_bottom > top
        })
}

#[cfg(not(windows))]
fn monitor_rect_from_winit(
    monitor: &slint::winit_030::winit::monitor::MonitorHandle,
) -> MonitorRect {
    let pos = monitor.position();
    let size = monitor.size();
    let w = size.width.min(i32::MAX as u32) as i32;
    let h = size.height.min(i32::MAX as u32) as i32;
    (
        pos.x,
        pos.y,
        pos.x.saturating_add(w),
        pos.y.saturating_add(h),
    )
}

#[cfg(not(windows))]
fn query_winit_monitors(window: &slint::Window) -> (Vec<MonitorRect>, Option<MonitorRect>) {
    use slint::winit_030::WinitWindowAccessor;

    window
        .with_winit_window(|w| {
            let all = w
                .available_monitors()
                .map(|m| monitor_rect_from_winit(&m))
                .collect::<Vec<_>>();
            let preferred = w
                .current_monitor()
                .or_else(|| w.primary_monitor())
                .map(|m| monitor_rect_from_winit(&m))
                .or_else(|| all.first().copied());
            (all, preferred)
        })
        .unwrap_or_default()
}

#[cfg(not(windows))]
fn center_window_on_monitor_rect(window: &slint::Window, monitor: MonitorRect) {
    let (left, top, right, bottom) = monitor;
    let mon_w = (right - left).max(0) as u32;
    let mon_h = (bottom - top).max(0) as u32;
    if mon_w == 0 || mon_h == 0 {
        return;
    }

    let size = window.size();
    let (min_w, min_h) = physical_min_size(window.scale_factor());
    let target_w = fit_dimension(size.width, min_w, mon_w);
    let target_h = fit_dimension(size.height, min_h, mon_h);
    if target_w != size.width || target_h != size.height {
        window.set_size(slint::PhysicalSize::new(target_w, target_h));
    }
    let x = left + ((mon_w - target_w) as i32 / 2).max(0);
    let y = top + ((mon_h - target_h) as i32 / 2).max(0);
    window.set_position(slint::PhysicalPosition::new(x, y));
}

#[cfg(not(windows))]
fn apply_non_windows_placement(
    window: &slint::Window,
    geom_opt: Option<WindowGeometry>,
    current_maximized: bool,
) -> bool {
    let (monitors, preferred_monitor) = query_winit_monitors(window);
    let Some(geom) = geom_opt else {
        if let Some(monitor) = preferred_monitor {
            center_window_on_monitor_rect(window, monitor);
        }
        return true;
    };
    // The saved rect is physical pixels at the scaling it was captured at, while
    // the layout (and therefore the minimum) is in logical pixels.
    let geom = geom.rescaled_to(window.scale_factor());

    let target_geom = if monitors.is_empty() {
        if !is_geometry_visible_on_any_monitor(&geom) {
            tracing::warn!("已保存的窗口位置不在当前显示器布局中，交由窗口管理器放置");
            return true;
        }
        geom
    } else if let Some((l, t, r, b)) = find_matching_monitor_rect(&geom, &monitors) {
        clamp_geometry_to_work_area(&geom, l, t, r, b)
    } else {
        tracing::warn!("已保存的窗口位置不在当前显示器布局中，居中至主显示器");
        if let Some(monitor) = preferred_monitor {
            center_window_on_monitor_rect(window, monitor);
        }
        return true;
    };

    window.set_size(slint::PhysicalSize::new(
        target_geom.width,
        target_geom.height,
    ));
    window.set_position(slint::PhysicalPosition::new(target_geom.x, target_geom.y));
    if target_geom.is_maximized && window.is_visible() {
        window.set_maximized(true);
    }

    if !window.is_visible() {
        return true;
    }

    let still_missing_placement =
        target_geom.is_maximized && !current_maximized && window.is_minimized();
    tracing::info!(
        "窗口位置已恢复: ({}, {}) {}x{} (最大化: {}, 已应用: {})",
        target_geom.x,
        target_geom.y,
        target_geom.width,
        target_geom.height,
        target_geom.is_maximized,
        !still_missing_placement
    );
    !still_missing_placement
}

/// True when a saved geometry is an on-screen rectangle this platform can use.
#[cfg(windows)]
pub fn is_geometry_visible_on_any_monitor(geom: &WindowGeometry) -> bool {
    unsafe {
        let check_w = geom.width.min(100) as i32;
        let check_h = geom.height.min(40) as i32;
        let rect = RECT {
            left: geom.x,
            top: geom.y,
            right: geom.x + check_w,
            bottom: geom.y + check_h,
        };
        let hmonitor = MonitorFromRect(&rect, MONITOR_DEFAULTTONULL);
        !hmonitor.is_invalid()
    }
}

/// True when a saved geometry is plausible for the current arrangement.
///
/// Deliberately weaker than the Win32 variant: see [`MAX_PLAUSIBLE_COORD`].
#[cfg(not(windows))]
pub fn is_geometry_visible_on_any_monitor(geom: &WindowGeometry) -> bool {
    geom.x.abs() <= MAX_PLAUSIBLE_COORD
        && geom.y.abs() <= MAX_PLAUSIBLE_COORD
        && geom.width >= MIN_WINDOW_WIDTH
        && geom.height >= MIN_WINDOW_HEIGHT
}

/// Apply the saved window placement (position / size / maximized), or leave
/// placement to the OS when there is nothing usable to restore.
///
/// Returns `true` once the placement is applied (or nothing is saved) and the
/// caller should stop retrying. `main.rs` retries because the OS window does not
/// exist until Slint starts the event loop: on Windows the HWND is missing, and
/// on the other platforms the winit backends may drop a `set_position` that
/// arrives before the window is shown.
///
/// `current_maximized` is the window's live maximized state, which decides
/// whether a missing maximize still needs to be (re-)requested.
///
/// On Windows this also centers the window on the monitor work area when the
/// saved rectangle is off-screen, because Win32 lets us query it. The other
/// platforms only skip the restore and let the window manager place the window
/// (Slint exposes no monitor geometry to center against); that is the better
/// default there anyway — winit/Cocoa/GTK apply their own cascade placement.
pub fn apply_restored_window_placement(
    window: &slint::Window,
    base_dir: &Path,
    current_maximized: bool,
) -> bool {
    let loaded = load_window_geometry(base_dir);

    #[cfg(not(windows))]
    {
        apply_non_windows_placement(window, loaded, current_maximized)
    }

    #[cfg(windows)]
    {
        let Some(geom) = loaded else {
            let Some(hwnd) = win32_window_handle(window) else {
                tracing::debug!("原生窗口句柄尚未就绪，稍后居中并约束初始窗口大小");
                return false;
            };
            center_window_on_monitor(hwnd, remember_scale(window));
            return true;
        };

        if !is_geometry_visible_on_any_monitor(&geom) {
            tracing::warn!("已保存的窗口位置不在当前显示器布局中，交由窗口管理器放置");
            if let Some(hwnd) = win32_window_handle(window) {
                center_window_on_monitor(hwnd, remember_scale(window));
            }
            return true;
        }

        let Some(hwnd) = win32_window_handle(window) else {
            // Slint has not created the OS window yet — the caller retries.
            tracing::debug!("原生窗口句柄尚未就绪，稍后恢复窗口位置");
            return false;
        };
        // The rect is physical pixels captured at whatever scaling the last run
        // had. The window currently lives on the monitor it was created on, so
        // its scale factor is what the size is converted to: the *logical* size
        // (that is, the UI the user chose) is what stays constant, not the pixel
        // count. Applying the raw rect instead is what shrank the window after a
        // scaling change and clipped the bottom of the layout.
        let scale = remember_scale(window);
        let geom = geom.rescaled_to(scale);
        unsafe {
            let check_w = geom.width.min(100) as i32;
            let check_h = geom.height.min(40) as i32;
            let rect = RECT {
                left: geom.x,
                top: geom.y,
                right: geom.x + check_w,
                bottom: geom.y + check_h,
            };
            let hmonitor = MonitorFromRect(&rect, MONITOR_DEFAULTTOPRIMARY);
            let mut mi = MONITORINFO {
                cbSize: std::mem::size_of::<MONITORINFO>() as u32,
                ..Default::default()
            };
            let clamped = if GetMonitorInfoW(hmonitor, &mut mi).as_bool() {
                clamp_geometry_to_work_area(
                    &geom,
                    mi.rcWork.left,
                    mi.rcWork.top,
                    mi.rcWork.right,
                    mi.rcWork.bottom,
                )
            } else {
                geom.clone()
            };

            let show_cmd = if !window.is_visible() {
                SW_HIDE.0 as u32
            } else if clamped.is_maximized {
                SW_SHOWMAXIMIZED.0 as u32
            } else {
                SW_SHOWNORMAL.0 as u32
            };
            let flags = if clamped.is_maximized {
                WPF_RESTORETOMAXIMIZED
            } else {
                WINDOWPLACEMENT_FLAGS::default()
            };
            let wp = WINDOWPLACEMENT {
                length: std::mem::size_of::<WINDOWPLACEMENT>() as u32,
                flags,
                showCmd: show_cmd,
                ptMinPosition: POINT { x: -1, y: -1 },
                ptMaxPosition: POINT { x: -1, y: -1 },
                rcNormalPosition: RECT {
                    left: clamped.x,
                    top: clamped.y,
                    right: clamped.x + clamped.width as i32,
                    bottom: clamped.y + clamped.height as i32,
                },
            };
            let _ = SetWindowPlacement(hwnd, &wp);
        }

        // If the window is currently hidden, placement was applied without displaying it.
        // Maximization will be applied when the window is actually shown (e.g. from the tray).
        if !window.is_visible() {
            return true;
        }

        // On Windows `is_maximized` follows the OS window, so a maximize request that
        // was dropped before the window existed shows up here and keeps the retry
        // alive. The `is_visible` half stops the retry once the window is really up,
        // so it cannot fight a user who restores a maximized window by hand.
        let still_missing_placement =
            geom.is_maximized && !current_maximized && window.is_minimized();

        tracing::info!(
            "窗口位置已恢复: ({}, {}) {}x{} (最大化: {}, 缩放: {}, 已应用: {})",
            geom.x,
            geom.y,
            geom.width,
            geom.height,
            geom.is_maximized,
            scale,
            !still_missing_placement
        );

        !still_missing_placement
    }
}

pub(super) static PLACEMENT_APPLIED: AtomicBool = AtomicBool::new(false);

/// Ensure the restored window placement has been applied once during the application lifecycle.
///
/// Returns `true` if placement was already applied or was successfully applied now.
/// Subsequent invocations (e.g. repeated tray hide/show cycles) are no-ops to avoid
/// corrupting the active OS window geometry or overwriting live maximized/restored states.
pub fn ensure_restored_window_placement(
    window: &slint::Window,
    base_dir: &Path,
    current_maximized: bool,
) -> bool {
    if PLACEMENT_APPLIED.load(Ordering::SeqCst) {
        return true;
    }
    if apply_restored_window_placement(window, base_dir, current_maximized) {
        if window.is_visible() {
            PLACEMENT_APPLIED.store(true, Ordering::SeqCst);
        }
        true
    } else {
        false
    }
}

#[cfg(test)]
pub fn reset_placement_applied_for_test() {
    PLACEMENT_APPLIED.store(false, Ordering::SeqCst);
}

/// The Win32 HWND behind a Slint window, when it exists.
#[cfg(windows)]
pub(crate) fn win32_window_handle(window: &slint::Window) -> Option<HWND> {
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};

    // `WindowHandle` owns the wrapper, so bind it before borrowing the raw one.
    let win_handle = window.window_handle();
    let handle = win_handle.window_handle().ok()?;
    // Copy the pointer out: `handle` borrows `win_handle`, which is dropped here.
    let raw = match handle.as_raw() {
        RawWindowHandle::Win32(h) => h.hwnd.get() as *mut std::ffi::c_void,
        _ => return None,
    };
    Some(HWND(raw))
}

/// Persist current window geometry to disk.
///
/// Windows reads it from `GetWindowPlacement` so a maximized window still saves
/// its *restorable* size; elsewhere Slint's `Window::size`/`is_maximized` are
/// used, which the winit backends keep at the pre-maximize size.
pub fn save_current_window_geometry(window: &slint::Window, base_dir: &Path) {
    #[cfg(windows)]
    {
        if let Some(hwnd) = win32_window_handle(window)
            && let Some(geom) = capture_window_geometry(hwnd, remember_scale(window))
        {
            save_window_geometry(base_dir, &geom);
        }
    }

    #[cfg(not(windows))]
    {
        let size = window.size();
        if size.width < MIN_WINDOW_WIDTH || size.height < MIN_WINDOW_HEIGHT {
            return;
        }
        let position = window.position();
        save_window_geometry(
            base_dir,
            &WindowGeometry {
                x: position.x,
                y: position.y,
                width: size.width,
                height: size.height,
                is_maximized: window.is_maximized(),
                scale: sane_scale(window.scale_factor()),
            },
        );
    }
}
