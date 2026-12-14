# Windows display scaling and window sizing

**Symptom**: on a Windows desktop with display scaling above 100%, the main
window opens with its bottom (or right edge) off the screen — the batch bar, the
last rows of the task list or a dialog footer are unreachable — and/or the window
comes back noticeably smaller than the size it was left at, with the toolbar
collapsed to icon-only buttons.

This runbook is the **change note** for the fix: what was wrong, why it only
showed up on Windows, what the new invariants are, and what is still open.

Affected files:

| File | Role |
| --- | --- |
| `crates/limedl-native/src/platform_win/geometry.rs` | persisted geometry, DPI conversion, `GetDpiForMonitor`, `WM_DPICHANGED` helper, work-area clamping, `logical_work_area` (Win32) |
| `crates/limedl-native/src/platform_win/geometry_winit.rs` | non-Windows monitor/scale matching, placement restore, and panel-reserved `logical_work_area` |
| `crates/limedl-native/src/platform_win/mod.rs` | `WM_DPICHANGED` subclass handler and callback wiring |
| `crates/limedl-native/src/platform_adapter.rs` | runtime DPI-change hook (`WM_DPICHANGED` / `WindowEvent::ScaleFactorChanged`) calling `apply_window_min_size` |
| `crates/limedl-native/src/ui_sync.rs` | `apply_window_min_size` and where it is called |
| `crates/limedl-native/ui/appwindow.slint` | the window floor is now a property instead of two constants |
| `crates/limedl-native/ui/components/{context_menu,speed_limit_dialog,settings_dialog,labs_dialog,setup_wizard}.slint` | small-viewport responsive bounds and `Flickable` scrolling |
| `crates/limedl-native/src/platform_win/tests.rs`, `src/ui_sync.rs` (`mod tests`), `src/ui_tests/layout.rs` | regression tests |

## 1. The three coordinate systems

Everything below is a unit bug in disguise, so start here:

- **Slint logical pixels** — every `px` in `ui/*.slint`, including
  `min-width`/`min-height`. The layout engine only ever sees these.
- **Physical pixels** — what `Window::size()` returns, what
  `Window::set_size()` takes, and what Win32's `GetWindowRect`,
  `GetWindowPlacement` and `MONITORINFO.rcWork` report. Winit sets
  per-monitor-V2 DPI awareness before the first window is created, so for this
  process there is no virtualisation: the numbers really are device pixels.
- **The conversion** is `Window::scale_factor()` — and before this fix the
  window-state layer never called it. `grep -r scale_factor crates/limedl-native/src`
  used to return only test code.

A physical rect compared against a logical constant is wrong by exactly the
scale factor. At 150% a window that is fine at 100% is 1.5x too small in layout
terms; at 200%, 2x.

## 2. What was wrong

### 2.1 The persisted rect was physical pixels with no DPI recorded

`window_state.json` stored `{x, y, width, height, is_maximized}` captured from
`GetWindowPlacement` (physical) and restored straight into `SetWindowPlacement`
(physical). That round trip is only correct while the scaling never changes.

The floors in that layer were physical too: `MIN_WINDOW_WIDTH/HEIGHT = 600x400`,
while the layout needs **860x560 logical**. So nothing in the restore path could
notice that a rect had become too small for the UI:

| saved at | restored at | logical size | layout floor |
| --- | --- | --- | --- |
| 1200x660 @ 100% | 100% | 1200x660 | ok |
| 1200x660 @ 100% | 125% | 960x528 | **height below 560** |
| 1200x660 @ 100% | 150% | 800x440 | **both below** |
| 1200x660 @ 100% | 200% | 600x330 | far below |

Triggers are ordinary: changing the scaling slider, docking/undocking a laptop,
or restoring a window that was last used on a different-DPI monitor.

### 2.2 The design minimum could exceed the monitor work area

`min-width: 860px; min-height: 560px;` were *logical* constants, and Windows
scaling shrinks the logical work area:

| display | scaling | logical work area (approx) | 860x560 fits? |
| --- | --- | --- | --- |
| 1920x1080 | 150% | 1280x688 | yes |
| 1366x768 | 150% | 910x485 | **no (height)** |
| 1920x1080 | 200% | 960x516 | **no (height)** |
| 1280x720 | 150% | 853x448 | **no (both)** |

The fit logic (`center_window_on_monitor`, `clamp_geometry_to_work_area`) shrank
an oversized window to the work area — in physical pixels — but the window
manager enforces the minimum window size *after* that. Two outcomes, both bad:

- the manager refuses to shrink the window below 560 logical px, so the window
  ends up taller than the desktop and its bottom hangs below the taskbar;
- or, if the minimum is not forwarded at all, the root element is laid out at
  560 while the client area is smaller, and the difference is clipped.

The main view has no window-level scroll (`appwindow.slint` is a fixed
`HorizontalLayout` with per-area scroll views), so anything clipped or off-screen
is simply unreachable. That is the "UI 显示不全" report.

Note the repository already documented the failing configuration: a comment in
`ui_tests/layout.rs` models "720p/768p at 125% DPI scaling, maximized work area
~1024x540" — and 540 is less than the declared `min-height: 560px`.

## 3. Why Windows only, and why CI did not catch it

Windows only:

- The Windows restore path deliberately bypasses Slint (`SetWindowPlacement`)
  because only Win32 reports the *unmaximized* rect; the other platforms go
  through `Window::set_size`/`set_position`, where winit keeps physical and
  logical in sync for us.
- 125%/150% scaling is the common case on Windows laptops, and DPI is
  per-monitor, so one machine routinely has two ratios.
- The window manager's minimum-size enforcement is what turns a
  slightly-wrong rect into an unreachable one.

CI did not catch it because:

1. The UI suite runs on `i_slint_backend_testing`. `win32_window_handle()` returns
   `None` there, so `apply_restored_window_placement` returns at the first
   `#[cfg(windows)]` branch and `capture_window_geometry` is never reached —
   the entire Win32 half of this module is untested by construction.
2. The size assertions read the **root element's** size
   (`TestUi::window_logical_size`). If the root is clamped to `min-height` while
   the client area is shorter, the assertion still says "inside the window".
3. `TestUi::set_scale_factor` dispatches a `ScaleFactorChanged` event to the
   scene; it does not model the OS. The 100%/200% cases in `ui_tests/layout.rs`
   pin that the layout doesn't mix units — not that the window fits.
4. `TestUi::set_window_size(1024, 540)` sets a size the real Windows backend
   refuses to produce (the `.slint` minimum is 860x560). The "small screen"
   cases therefore exercise a state the shipped binary cannot enter.

## 4. The fix

### Invariants

1. A **size** is persisted and restored in *logical* pixels; a **position** stays
   physical (the window manager owns it).
2. The floor is `MIN_LOGICAL_WIDTH/HEIGHT x scale`, and it may be lowered at
   runtime to whatever the monitor work area offers.
3. The work area always wins over the design minimum. The design minimum wins
   over nothing else.
4. No component may compare a physical rect against a logical constant.

### `platform_win/geometry.rs`

- `WindowGeometry` gained `scale: f32` with
  `#[serde(default = "default_scale")]`, so a file written before the change
  loads as 1.0 (what 100% desktops were captured at). `Eq` had to go: `f32`.
- `WindowGeometry::rescaled_to(target)` converts a rect to another ratio while
  preserving its *logical* size (`width / from * to`, rounded — 125% and 175%
  land on fractional pixels).
- `MIN_LOGICAL_WIDTH/HEIGHT = 860.0/560.0` mirrors the `.slint` constants, plus
  `sane_scale` (a 0.0/NaN ratio becomes 1.0), `physical_min_size(scale)` and
  `fit_dimension(current, minimum, available)`.
- `clamp_geometry_to_work_area` now raises to `physical_min_size(geom.scale)` and
  never past the work area; `center_window_on_monitor` uses the same
  `fit_dimension` (it used to only ever shrink).
- `capture_window_geometry(hwnd, scale)` takes the ratio from the caller.
  The two callers differ:
  - `save_current_window_geometry(window, ..)` has a Slint window → uses
    `remember_scale(window)`;
  - `save_geometry_if_configured(hwnd)` runs inside the Win32 subclass
    (`WM_SIZE` / `WM_EXITSIZEMOVE`) and only has an `HWND`, so it reads
    `LAST_SCALE_FACTOR`. When no window-bearing path has recorded a ratio yet
    (first `WM_SIZE` during window creation) the save is **skipped** rather than
    written with a guessed ratio; the next event or the close/quit path carries
    the real one. `WM_DPICHANGED` refreshes `LAST_SCALE_FACTOR` from `WPARAM`
    before `DefSubclassProc` runs so live DPI transitions never pair new pixels
    with a stale scale.
- The restore path identifies the target monitor from the saved coordinates
  first, queries that monitor's own scale (`GetDpiForMonitor` on Windows,
  `MonitorHandle::scale_factor` on non-Windows), updates `LAST_SCALE_FACTOR`,
  rescales via `geom.rescaled_to(target_scale)`, clamps to the target work area,
  and applies the placement. The log line records the **clamped** rect and
  target scale:

  ```
  窗口位置已恢复: (120, 80) 1800x990 (最大化: false, 缩放: 1.5, 已应用: true)
  ```

- `logical_work_area(window) -> Option<(f32, f32)>`: the monitor work area in
  logical pixels, for the `.slint` floor. `None` until the window exists. On
  non-Windows platforms `geometry_winit.rs` subtracts a 48 logical-px reserve
  (`NON_WINDOWS_PANEL_RESERVE_HEIGHT`) for OS panels/Dock.

### `ui_sync.rs`

```rust
pub fn apply_window_min_size(ui: &MainWindow) {
    let Some((work_w, work_h)) = platform_win::logical_work_area(ui.window()) else { return; };
    let (min_w, min_h) = min_size_for_work_area(work_w, work_h);
    // set_min_window_width / set_min_window_height, with a 0.5px epsilon
}
```

`min_size_for_work_area` is the pure part:

- subtract a frame allowance (16 logical px width, 48 px height) because the work
  area sizes the whole framed window while the Slint minimum sizes the client
  area;
- clamp to `[480x320, 860x560]` — never above the design minimum, never so small
  that the layout has nothing left.

It is called **before** every placement attempt, and once more after the
placement lands (the window may have moved to another monitor):

- `schedule_window_placement_restore` — startup; the first call is a no-op (no
  HWND before `show()`), the 250 ms retry loop then applies it before each
  `ensure_restored_window_placement`, and once more when that returns `true`;
- `restore_and_show_window` — the tray / secondary-instance path.

### `ui/appwindow.slint`

```slint
in property <length> min_window_width: 860px;
in property <length> min_window_height: 560px;
min-width: root.min_window_width;
min-height: root.min_window_height;
```

This is the part that actually lets the window shrink: a static
`min-height: 560px` is a hard constraint for the window manager, so no amount of
clamping in Rust could fit the window on a 485-logical-px-tall desktop.

## 5. Data format and compatibility

| situation | behaviour |
| --- | --- |
| old `window_state.json` (no `scale`) read by this build | loads as `scale: 1.0` |
| new file read by an older build | `scale` is an unknown field and serde ignores it; the rest restores as before |
| rect smaller than the 600x400 physical floor | still rejected on load (corrupt/zeroed file guard) |
| rect smaller than the *layout* floor | no longer a load-time rejection: it is raised on restore, at the current ratio |

`MIN_WINDOW_WIDTH/HEIGHT` keep their names and values; their doc comment now says
explicitly that they are a **sanity floor**, not the layout minimum.

## 6. Behaviour changes a reviewer should expect

- A window restored after a scaling change keeps its *logical* size, so it has
  **more physical pixels** at a higher ratio (1800x990 physical instead of
  1200x660). That is the intended meaning of "the same window".
- On a desktop that cannot display 860x560, the window's floor is lowered to fit
  (down to 480x320). The user can then resize the window smaller than the design
  minimum — that is the trade for keeping every row reachable.
- The first `WM_SIZE` after startup may not persist geometry (no ratio known
  yet). Crash-recovery geometry can therefore lag by one size/position event.
- The restore log line gained `缩放: x`.
- Mixed-DPI setups: see the limitation below before assuming it is exact.

## 7. Tests added

`platform_win/tests.rs`:

| test | pins |
| --- | --- |
| `geometry_keeps_its_logical_size_across_display_scaling_changes` | 1200x660@100% → 1800x990@150%, round trip back, 125% rounding, and a legacy JSON without `scale` |
| `a_restored_window_is_raised_to_the_design_minimum` | a 700x500 rect is raised to 860x560 at 100% |
| `the_work_area_wins_over_the_design_minimum` | 1366x728 physical work area at 150%: width raised to 1290, height kept at 660 |
| `the_window_floor_defaults_to_the_design_minimum` | the `.slint` properties exist and start at 860/560 |

`ui_sync.rs` (`mod tests`): `min_size_for_work_area` for 1280x688, 910x485,
1024x540, 3840x2100 and an absurdly small desktop.

What they deliberately do **not** cover: the Win32 calls themselves. They cannot —
there is no window in the test process. That is why section 8 exists.

## 8. Manual verification

Run at 150% (or 200%) on 1366x768 / 1920x1080:

1. Delete `window_state.json` from the app data directory (`%LOCALAPPDATA%\limedl\`
   on Windows, or `$LIMEDL_DATA_DIR`), start at 100%, resize to something known
   (e.g. 1200x660), quit.
2. Set the scaling to 150%, start again. Expect the log line
   `... 1800x990 ... 缩放: 1.5 ...` and a window whose *visual* size matches step 1.
3. Small screen + high scaling: the window must sit fully inside the work area;
   the sidebar must still scroll; the batch bar must be reachable.
4. Legacy file: remove the `scale` field from `window_state.json` and start —
   it must load (treated as 1.0) without a crash or a degenerate window.
5. Maximize, restore, move between monitors if available; the window must never
   end up larger than the monitor it is on.

## 9. Known limitations / follow-ups

1. **Non-Windows floor approximation.** `logical_work_area` on macOS/Linux uses
   the full monitor size from winit minus a fixed 48 logical-px panel/Dock
   reserve (`NON_WINDOWS_PANEL_RESERVE_HEIGHT`) because winit does not expose the
   OS work area directly. That avoids overflowing past standard panels, though
   unusually tall or multi-edge panels can differ from 48 px.
2. **DPI awareness** comes from winit at runtime; the portable exe carries no
   manifest entry. If packaging ever adds a manifest with system-DPI awareness,
   this whole layer needs revisiting (`GetWindowPlacement` would start returning
   virtualised coordinates).
3. **The floor is duplicated** between `ui/appwindow.slint` and
   `ui_sync::DESIGN_MIN_*` (`geometry::MIN_LOGICAL_*`). One side is compiled by
   slint-build, so there is no shared constant; the tests pin both.
4. **Tray hide/show latch.** The persisted-geometry latch (`PLACEMENT_APPLIED`)
   is intentionally untouched so a tray hide/show cycle does not yank a moved
   window back to its startup coordinates; `apply_window_min_size` still runs on
   tray show and on `WM_DPICHANGED` / `WindowEvent::ScaleFactorChanged`.

## 10. Rollback

Revert the three source files; no data migration is needed (older builds ignore
the extra `scale` field). Keep this document and the troubleshooting entry only
if the symptom is still reproducible.
