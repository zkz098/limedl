use super::geometry::{MIN_WINDOW_HEIGHT, MIN_WINDOW_WIDTH, PLACEMENT_APPLIED};
use super::*;

#[test]
fn os_description_is_non_empty() {
    assert!(!os_description().trim().is_empty());
}

#[test]
fn logon_time_is_sane_when_available() {
    // The shell handle may be unavailable in exotic hosts; validate shape.
    if let Some(secs) = seconds_since_shell_start() {
        assert!(secs < 60 * 60 * 24 * 365, "implausible shell age: {secs}");
    }
    // Only a shell that started "right now" can match a zero window.
    assert!(!launched_at_logon(std::time::Duration::ZERO));
}

#[test]
fn window_geometry_save_and_load_roundtrip() {
    let temp_dir =
        std::env::temp_dir().join(format!("limedl_test_win_geom_{}", std::process::id()));
    let _ = std::fs::create_dir_all(&temp_dir);

    let geom = WindowGeometry {
        x: 250,
        y: 180,
        width: 1280,
        height: 800,
        is_maximized: false,
        scale: 1.0,
    };

    save_window_geometry(&temp_dir, &geom);
    let loaded = load_window_geometry(&temp_dir);
    assert_eq!(loaded, Some(geom));

    // Test invalid/too-small dimensions are rejected
    let invalid_geom = WindowGeometry {
        x: 100,
        y: 100,
        width: 200, // too small
        height: 150,
        is_maximized: false,
        scale: 1.0,
    };
    save_window_geometry(&temp_dir, &invalid_geom);
    assert_eq!(load_window_geometry(&temp_dir), None);

    let _ = std::fs::remove_dir_all(&temp_dir);
}

#[test]
fn test_clamp_geometry_to_work_area() {
    // 1. In-bounds geometry is preserved
    let normal = WindowGeometry {
        x: 100,
        y: 50,
        width: 1280,
        height: 720,
        is_maximized: false,
        scale: 1.0,
    };
    let clamped = clamp_geometry_to_work_area(&normal, 0, 0, 1920, 1040);
    assert_eq!(clamped, normal);

    // 2. Oversized geometry (from 4K/2K display to 1366x768 display) is clamped
    let oversized = WindowGeometry {
        x: 200,
        y: 100,
        width: 2560,
        height: 1440,
        is_maximized: true,
        scale: 1.0,
    };
    let clamped = clamp_geometry_to_work_area(&oversized, 0, 0, 1366, 728);
    assert_eq!(clamped.width, 1366);
    assert_eq!(clamped.height, 728);
    assert_eq!(clamped.x, 0);
    assert_eq!(clamped.y, 0);
    assert!(clamped.is_maximized);

    // 3. Right/bottom hanging geometry is shifted inside
    let hanging = WindowGeometry {
        x: 1500,
        y: 800,
        width: 1200,
        height: 700,
        is_maximized: false,
        scale: 1.0,
    };
    let clamped = clamp_geometry_to_work_area(&hanging, 0, 0, 1920, 1080);
    assert_eq!(clamped.width, 1200);
    assert_eq!(clamped.height, 700);
    assert_eq!(clamped.x, 720); // 1920 - 1200 = 720
    assert_eq!(clamped.y, 380); // 1080 - 700 = 380

    // 4. Geometry left/above work area is clamped to top-left
    let off_top_left = WindowGeometry {
        x: -200,
        y: -100,
        width: 1000,
        height: 600,
        is_maximized: false,
        scale: 1.0,
    };
    let clamped = clamp_geometry_to_work_area(&off_top_left, 0, 0, 1920, 1080);
    assert_eq!(clamped.x, 0);
    assert_eq!(clamped.y, 0);
    assert_eq!(clamped.width, 1000);
    assert_eq!(clamped.height, 600);
}

/// A geometry saved by an earlier run must survive the round trip through
/// both gates: the load-time size filter and the off-screen guard. Only when
/// both accept it is the saved window restored instead of the OS default.
///
/// Uses (0,0), the one origin that resolves to a monitor in every layout,
/// because CI runners are frequently single-display.
#[test]
fn saved_geometry_passes_the_visibility_guard() {
    let dir = tempfile::tempdir().unwrap();
    let base = dir.path();

    let saved = WindowGeometry {
        x: 0,
        y: 0,
        width: 1024,
        height: 720,
        is_maximized: true,
        scale: 1.0,
    };
    save_window_geometry(base, &saved);
    let loaded = load_window_geometry(base).expect("geometry must round trip");
    assert!(is_geometry_visible_on_any_monitor(&loaded));
}

/// A window that lived on a since-disconnected monitor keeps coordinates no
/// current layout can reach; restoring them would place it off-screen.
#[test]
fn off_screen_geometry_is_rejected_by_the_guard() {
    let stale = WindowGeometry {
        x: 40_000,
        y: 30_000,
        width: 1024,
        height: 720,
        is_maximized: false,
        scale: 1.0,
    };
    assert!(!is_geometry_visible_on_any_monitor(&stale));
}

/// The load filter drops windows that are too small to be usable, so a
/// degenerate saved size can never be restored. Runs on every platform.
#[test]
fn undersized_geometry_is_rejected_on_load() {
    let dir = tempfile::tempdir().unwrap();
    let too_small = WindowGeometry {
        x: 10,
        y: 10,
        width: MIN_WINDOW_WIDTH - 1,
        height: MIN_WINDOW_HEIGHT,
        is_maximized: false,
        scale: 1.0,
    };
    save_window_geometry(dir.path(), &too_small);
    assert_eq!(load_window_geometry(dir.path()), None);
}

#[test]
fn get_base_dir_roundtrip() {
    let temp = tempfile::tempdir().unwrap();
    let p = temp.path().to_path_buf();
    set_base_dir(p.clone());
    assert_eq!(get_base_dir(), Some(p));
}

#[test]
fn ensure_restored_window_placement_is_idempotent() {
    use slint::ComponentHandle;

    i_slint_backend_testing::init_no_event_loop();
    let ui = crate::MainWindow::new().unwrap();
    reset_placement_applied_for_test();
    assert!(!PLACEMENT_APPLIED.load(Ordering::SeqCst));
    PLACEMENT_APPLIED.store(true, Ordering::SeqCst);
    let temp = tempfile::tempdir().unwrap();
    assert!(ensure_restored_window_placement(
        ui.window(),
        temp.path(),
        false
    ));
    reset_placement_applied_for_test();
}

#[test]
fn test_trim_working_set() {
    trim_working_set();
}

#[test]
fn test_window_visibility_channel() {
    let mut rx = subscribe_window_visibility();
    set_window_visible(false);
    assert!(!is_window_visible());
    assert!(!*rx.borrow_and_update());

    set_window_visible(true);
    assert!(is_window_visible());
    assert!(*rx.borrow_and_update());
}

#[test]
fn find_matching_monitor_rect_matches_active_and_rejects_disconnected() {
    let monitors = [(0, 0, 1920, 1080), (1920, 0, 3840, 1080)];

    // Primary display hit.
    let on_primary = WindowGeometry {
        x: 120,
        y: 80,
        width: 1280,
        height: 720,
        is_maximized: false,
        scale: 1.0,
    };
    assert_eq!(
        find_matching_monitor_rect(&on_primary, &monitors),
        Some((0, 0, 1920, 1080))
    );

    // Secondary display hit.
    let on_secondary = WindowGeometry {
        x: 2050,
        y: 120,
        width: 1280,
        height: 720,
        is_maximized: false,
        scale: 1.0,
    };
    assert_eq!(
        find_matching_monitor_rect(&on_secondary, &monitors),
        Some((1920, 0, 3840, 1080))
    );

    // Disconnected third monitor (even within MAX_PLAUSIBLE_COORD) is rejected.
    let disconnected = WindowGeometry {
        x: 4200,
        y: 100,
        width: 1280,
        height: 720,
        is_maximized: false,
        scale: 1.0,
    };
    assert_eq!(find_matching_monitor_rect(&disconnected, &monitors), None);
}

/// A rect captured at one display scaling has to come back with the same
/// *logical* size at another one.
///
/// The regression: the file stored physical pixels only, so a 1200x660 window
/// saved on a 100% desktop was restored as 1200x660 physical on a 150% one —
/// 800x440 logical, far under the 860x560 layout minimum, which clipped the
/// toolbar and the bottom of the list.
#[test]
fn geometry_keeps_its_logical_size_across_display_scaling_changes() {
    let saved = WindowGeometry {
        x: 120,
        y: 80,
        width: 1200,
        height: 660,
        is_maximized: false,
        scale: 1.0,
    };

    let at_150 = saved.rescaled_to(1.5);
    assert_eq!((at_150.width, at_150.height), (1800, 990));
    assert_eq!((at_150.x, at_150.y), (120, 80));
    assert_eq!(at_150.scale, 1.5);

    // Round trip: the logical size is what is preserved, not the pixel count.
    let back = at_150.rescaled_to(1.0);
    assert_eq!((back.width, back.height), (1200, 660));

    // 125% is the most common laptop step and produces fractional pixels.
    let at_125 = saved.rescaled_to(1.25);
    assert_eq!((at_125.width, at_125.height), (1500, 825));

    // A legacy file (no `scale` field) behaves as if captured at 100%.
    let legacy: WindowGeometry =
        serde_json::from_str(r#"{"x":10,"y":20,"width":1200,"height":660,"is_maximized":false}"#)
            .expect("a scale-less file still loads");
    assert_eq!(legacy.scale, 1.0);
    assert_eq!(legacy.rescaled_to(2.0).width, 2400);
}

/// The restore path must never hand the window manager a rect below the layout
/// minimum: an undersized saved rect is raised to `MIN_LOGICAL_*` at the current
/// scale (and the stored scale is sanitized on the way out).
#[test]
fn a_restored_window_is_raised_to_the_design_minimum() {
    let tiny = WindowGeometry {
        x: 0,
        y: 0,
        width: 700,
        height: 500,
        is_maximized: false,
        scale: 1.0,
    };
    let clamped = clamp_geometry_to_work_area(&tiny, 0, 0, 1920, 1040);
    // 860x560, i.e. `MIN_LOGICAL_WIDTH` x `MIN_LOGICAL_HEIGHT` at 100%.
    assert_eq!((clamped.width, clamped.height), (860, 560));
    assert_eq!(clamped.scale, 1.0);
}

/// …but the monitor still wins. On 1366x768 at 150% the work area is only
/// 1366x728 physical while the 860x560 logical minimum is 1290x840 physical, so
/// the height cannot be satisfied; the clamp must stop at the work area instead
/// of pushing the window off the bottom of the screen. `ui_sync` lowers the
/// `.slint` minimum for this case.
#[test]
fn the_work_area_wins_over_the_design_minimum() {
    let saved = WindowGeometry {
        x: 0,
        y: 0,
        width: 1200,
        height: 660,
        is_maximized: false,
        scale: 1.5,
    };
    let clamped = clamp_geometry_to_work_area(&saved, 0, 0, 1366, 728);
    assert_eq!(
        clamped.width, 1290,
        "raised to the design minimum, which fits"
    );
    assert_eq!(
        clamped.height, 660,
        "kept as-is: the minimum is taller than the screen"
    );
    assert_eq!(clamped.scale, 1.5);
}

/// The window floor lives in the `.slint` file and starts at the design value;
/// only `ui_sync::apply_window_min_size` may lower it, and only once a native
/// window exists to measure.
#[test]
fn the_window_floor_defaults_to_the_design_minimum() {
    i_slint_backend_testing::init_no_event_loop();
    let ui = crate::MainWindow::new().unwrap();
    assert_eq!(ui.get_min_window_width(), 860.0);
    assert_eq!(ui.get_min_window_height(), 560.0);
}

#[test]
fn wm_dpichanged_wparam_decodes_scale_factor() {
    assert_eq!(dpi_wparam_to_scale(96), Some(1.0));
    assert_eq!(dpi_wparam_to_scale(120), Some(1.25));
    assert_eq!(dpi_wparam_to_scale(144), Some(1.5));
    assert_eq!(dpi_wparam_to_scale(192), Some(2.0));
    // Win32 packs X DPI in the low word and Y DPI in the high word.
    assert_eq!(dpi_wparam_to_scale((144 << 16) | 144), Some(1.5));
    assert_eq!(dpi_wparam_to_scale(0), None);
}

#[test]
fn mixed_dpi_monitor_match_picks_target_monitor_scale() {
    let monitors = vec![
        MonitorInfo {
            rect: (0, 0, 1920, 1080),
            scale: 1.0,
        },
        MonitorInfo {
            rect: (1920, 0, 5760, 2160),
            scale: 1.5,
        },
    ];
    let saved_on_secondary = WindowGeometry {
        x: 2040,
        y: 120,
        width: 1200,
        height: 660,
        is_maximized: false,
        scale: 1.0,
    };

    let target = find_matching_monitor(&saved_on_secondary, &monitors)
        .expect("saved rect must match the secondary monitor");
    assert_eq!(target.scale, 1.5);
    let rescaled = saved_on_secondary.rescaled_to(target.scale);
    assert_eq!((rescaled.width, rescaled.height), (1800, 990));
    assert_eq!(rescaled.scale, 1.5);
}

#[test]
fn non_windows_work_area_reserves_panel_height() {
    assert_eq!(
        non_windows_logical_work_area(1920, 1080, 1.5),
        (1280.0, 720.0 - NON_WINDOWS_PANEL_RESERVE_HEIGHT)
    );
    assert_eq!(
        non_windows_logical_work_area(1366, 768, 1.5),
        (1366.0 / 1.5, 768.0 / 1.5 - NON_WINDOWS_PANEL_RESERVE_HEIGHT)
    );
    assert_eq!(non_windows_logical_work_area(320, 40, 1.0), (320.0, 0.0));
}
