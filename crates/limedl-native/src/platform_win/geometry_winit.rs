#[cfg(any(not(windows), test))]
use super::geometry::{WindowGeometry, sane_scale};
#[cfg(not(windows))]
use super::geometry::{
    clamp_geometry_to_work_area, fit_dimension, is_geometry_visible_on_any_monitor,
    physical_min_size,
};

/// Physical pixel monitor rectangle `(left, top, right, bottom)`.
#[cfg(any(not(windows), test))]
pub type MonitorRect = (i32, i32, i32, i32);

/// Monitor physical bounds paired with its display scaling factor.
#[cfg(any(not(windows), test))]
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MonitorInfo {
    pub rect: MonitorRect,
    pub scale: f32,
}

/// Logical height reserved on non-Windows desktops for the OS panel, top bar,
/// or Dock because winit exposes full monitor dimensions rather than the work area.
#[cfg(any(not(windows), test))]
pub const NON_WINDOWS_PANEL_RESERVE_HEIGHT: f32 = 48.0;

/// Compute the conservative logical work area from physical monitor dimensions
/// and `scale`, subtracting [`NON_WINDOWS_PANEL_RESERVE_HEIGHT`].
#[cfg(any(not(windows), test))]
pub fn non_windows_logical_work_area(phys_w: u32, phys_h: u32, scale: f32) -> (f32, f32) {
    let scale = sane_scale(scale);
    let logical_w = phys_w as f32 / scale;
    let logical_h = (phys_h as f32 / scale - NON_WINDOWS_PANEL_RESERVE_HEIGHT).max(0.0);
    (logical_w, logical_h)
}

#[cfg(any(not(windows), test))]
fn titlebar_probe_intersects(geom: &WindowGeometry, rect: MonitorRect) -> bool {
    let check_w = geom.width.min(100) as i32;
    let check_h = geom.height.min(40) as i32;
    let probe_left = geom.x;
    let probe_top = geom.y;
    let probe_right = geom.x.saturating_add(check_w);
    let probe_bottom = geom.y.saturating_add(check_h);
    let (left, top, right, bottom) = rect;
    probe_left < right && probe_right > left && probe_top < bottom && probe_bottom > top
}

/// Return the monitor `(left, top, right, bottom)` rectangle whose area
/// intersects the saved window's titlebar probe (`min(w, 100) x min(h, 40)`),
/// or `None` if the saved window would sit off-screen across all monitors.
#[cfg(test)]
pub fn find_matching_monitor_rect(
    geom: &WindowGeometry,
    monitors: &[MonitorRect],
) -> Option<MonitorRect> {
    monitors
        .iter()
        .copied()
        .find(|&rect| titlebar_probe_intersects(geom, rect))
}

/// Return the [`MonitorInfo`] whose bounds intersect the saved window's
/// titlebar probe (`min(w, 100) x min(h, 40)`), preserving its per-monitor scale.
#[cfg(any(not(windows), test))]
pub fn find_matching_monitor(
    geom: &WindowGeometry,
    monitors: &[MonitorInfo],
) -> Option<MonitorInfo> {
    monitors
        .iter()
        .copied()
        .find(|mon| titlebar_probe_intersects(geom, mon.rect))
}

#[cfg(not(windows))]
fn monitor_info_from_winit(
    monitor: &slint::winit_030::winit::monitor::MonitorHandle,
) -> MonitorInfo {
    let pos = monitor.position();
    let size = monitor.size();
    let w = size.width.min(i32::MAX as u32) as i32;
    let h = size.height.min(i32::MAX as u32) as i32;
    MonitorInfo {
        rect: (
            pos.x,
            pos.y,
            pos.x.saturating_add(w),
            pos.y.saturating_add(h),
        ),
        scale: sane_scale(monitor.scale_factor() as f32),
    }
}

#[cfg(not(windows))]
fn query_winit_monitors(window: &slint::Window) -> (Vec<MonitorInfo>, Option<MonitorInfo>) {
    use slint::winit_030::WinitWindowAccessor;

    window
        .with_winit_window(|w| {
            let all = w
                .available_monitors()
                .map(|m| monitor_info_from_winit(&m))
                .collect::<Vec<_>>();
            let preferred = w
                .current_monitor()
                .or_else(|| w.primary_monitor())
                .map(|m| monitor_info_from_winit(&m))
                .or_else(|| all.first().copied());
            (all, preferred)
        })
        .unwrap_or_default()
}

/// Work area of the monitor the window is on, in *logical* pixels.
///
/// winit exposes the full monitor size rather than the work area, so this
/// reserves [`NON_WINDOWS_PANEL_RESERVE_HEIGHT`] logical px for desktop panels
/// or the macOS Dock.
#[cfg(not(windows))]
pub fn logical_work_area(window: &slint::Window) -> Option<(f32, f32)> {
    let (monitors, preferred) = query_winit_monitors(window);
    let mon = preferred.or_else(|| monitors.first().copied())?;
    let (left, top, right, bottom) = mon.rect;
    let width = (right - left).max(0) as u32;
    let height = (bottom - top).max(0) as u32;
    Some(non_windows_logical_work_area(width, height, mon.scale))
}

#[cfg(not(windows))]
fn center_window_on_monitor_info(window: &slint::Window, monitor: MonitorInfo) {
    let (left, top, right, bottom) = monitor.rect;
    let mon_w = (right - left).max(0) as u32;
    let mon_h = (bottom - top).max(0) as u32;
    if mon_w == 0 || mon_h == 0 {
        return;
    }

    let size = window.size();
    let (min_w, min_h) = physical_min_size(monitor.scale);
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
pub(super) fn apply_non_windows_placement(
    window: &slint::Window,
    geom_opt: Option<WindowGeometry>,
    current_maximized: bool,
) -> bool {
    let (monitors, preferred_monitor) = query_winit_monitors(window);
    let Some(geom) = geom_opt else {
        if let Some(monitor) = preferred_monitor {
            center_window_on_monitor_info(window, monitor);
        }
        return true;
    };

    let target_geom = if monitors.is_empty() {
        let geom = geom.rescaled_to(window.scale_factor());
        if !is_geometry_visible_on_any_monitor(&geom) {
            tracing::warn!("已保存的窗口位置不在当前显示器布局中，交由窗口管理器放置");
            return true;
        }
        geom
    } else if let Some(mon) = find_matching_monitor(&geom, &monitors) {
        // Rescale against the target monitor's scale before clamping to its bounds.
        let geom = geom.rescaled_to(mon.scale);
        let (l, t, r, b) = mon.rect;
        clamp_geometry_to_work_area(&geom, l, t, r, b)
    } else {
        tracing::warn!("已保存的窗口位置不在当前显示器布局中，居中至主显示器");
        if let Some(monitor) = preferred_monitor {
            center_window_on_monitor_info(window, monitor);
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
        "窗口位置已恢复: ({}, {}) {}x{} (最大化: {}, 缩放: {}, 已应用: {})",
        target_geom.x,
        target_geom.y,
        target_geom.width,
        target_geom.height,
        target_geom.is_maximized,
        target_geom.scale,
        !still_missing_placement
    );
    !still_missing_placement
}
