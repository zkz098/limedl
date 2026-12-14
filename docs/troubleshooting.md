# Troubleshooting

Known issues and accepted warnings. New issues with a non-zero exit code are
still real problems.

## Mirror anti-abuse `403` (e.g. Tsinghua TUNA)

**Symptom**: the browser can download the same URL but limedl returns
`403 Forbidden`, with
`http status 403 Forbidden (server anti-abuse check rejected this client; update the default User-Agent in Settings or try another mirror)`.

**Cause**: the TUNA edge (`mirrors.tuna.tsinghua.edu.cn`) classifies clients by
UA: a UA that claims to be a browser but whose version is outdated or not yet
released is treated as "uncommon software" (a disguised browser) and rejected.
Measured 2026-09, with Chrome 154 stable at the time:

| UA | Result |
| --- | --- |
| `Chrome/124` (old built-in default) | GET 403; HEAD 200 (HEAD is exempt, so probing looked fine) |
| `Chrome/137`–`Chrome/141` | 206 OK |
| `Chrome/143`, `Chrome/145` | 403 (unreleased versions are rejected too) |
| `curl/8.7.1`, `aria2/1.37.0`, `limedl/0.3.13` | 206 (tool UAs take another path) |
| IPv4 egress | all UAs 403 when the whole subnet is flagged; IPv6 works |

**Handling**:

1. Bump the built-in UA: change
   `crates/limedl-core/src/types/settings.rs::default_http_user_agent()` to the
   current stable Chrome major, and sync the UI copy and i18n.
2. Existing `settings.json` does **not** follow automatically (the user's custom
   value is preserved); clear the Default User-Agent in Settings or type a new
   browser UA.
3. If it still 403s after the UA update, compare `curl -4` / `curl -6`: when the
   IPv4 subnet is flagged by TUNA you need a different network or IPv6.
4. This is server policy, not a limedl Referer problem; the code already detects
   anti-abuse pages and skips pointless Referer probing.

## CDN service tests (hermetic via injectable provider & speed-test runner)

`CdnAccelerator` accepts injectable `CdnProvider` and `CdnSpeedTestRunner`
strategies (`CdnAccelerator::with_provider_and_runner`), and `cdn::tests::service_tests`
exercises `CdnService::monitor_test` deterministically against offline test
implementations without hitting Cloudflare or the public internet.

## A download keeps the machine awake (or sleep is not inhibited)

`settings.json` → `power.preventSleep` (default on, Settings → Appearance) holds
an OS keep-awake lock **only while a task is running**: the last task to finish
releases it, and the display is free to turn off throughout. It never covers the
laptop lid or a manual suspend.

If the machine will not sleep after the queue drains, the lock is still held —
check with `systemd-inhibit --list` (Linux, `WHO` is `limedl`),
`pmset -g assertions` (macOS, `limedl: active downloads`) or `powercfg /requests`
(Windows, as administrator). On Windows the flag is per-thread, so an
`ES_SYSTEM_REQUIRED` requirement that outlives its release means the lock was
taken and released by different threads; `power.rs` logs an error in that case.

In the other direction, nothing is logged as broken when sleep is simply *not*
inhibited on Linux:

```
系统电源管理: 申请防休眠锁失败，下载将继续但系统可能休眠: logind Inhibit:
org.freedesktop.DBus.Error.AccessDenied: Permission denied
```

That is logind refusing the `Inhibit` lock (polkit's `inhibit-block-sleep` /
`inhibit-block-idle` needs an *active* local session), not a limedl bug —
`systemd-inhibit --what=idle:sleep --why=test sleep 1` fails the same way in the
same session (reproduced under WSL2, where the session is not active). It is
logged once per download session, and the download continues regardless. There is
also no fallback for a system without logind: such a host keeps its own power
policy.

## Windows display scaling: the UI is cut off, or the window is taller than the screen

**Symptom**: with display scaling at 125% or more, the main window opens with its
bottom (batch bar, last list rows) or right edge off the screen, and/or comes back
much smaller than it was left at (toolbar collapsed to icon-only buttons). At
100% everything is fine.

**Cause**: two unit bugs that were fixed together — the saved window rect was
physical pixels with no DPI recorded (so a rect captured at 100% became a
logically smaller window at 150%), and the window minimum (860x560 *logical* px)
could exceed the *logical* work area of a scaled desktop (1366x768 at 150% is
~910x485), which forced the window taller than the screen. Full analysis, the new
invariants and the remaining limitations:
[windows-hidpi-window-sizing.md](windows-hidpi-window-sizing.md).

**On a build without the fix**:

1. Delete `window_state.json` from the app data directory (the one holding
   `downloads/`: `%LOCALAPPDATA%\limedl\` on Windows, or whatever
   `LIMEDL_DATA_DIR` points at); the next start uses the preferred size instead
   of the saved rect.
2. Maximizing the window avoids the min-size problem, because the window manager
   sizes a maximized window to the work area.
3. Setting the display scaling back to 100% is the only way to make an *existing*
   saved rect behave as it did, because the rect is stored in physical pixels.

**With the fix**, the restore log line carries the ratio it converted to:

```
窗口位置已恢复: (120, 80) 1800x990 (最大化: false, 缩放: 1.5, 已应用: true)
```

If that line reports a rect that still exceeds the monitor, see the mixed-DPI
limitation in the runbook before filing a bug.

## Accepted warnings (do not need fixing)

These used to be documented here and all came from the retired Tauri shell
(`src-tauri/`), which has been removed:

- **`LNK4078` "multiple `.rsrc` sections"** — came from `src-tauri/build.rs`
  embedding a ComCtl32 v6 manifest while `tauri_build::build()` embedded one
  through `tauri-winres`. `crates/limedl-native/build.rs` embeds exactly one
  resource object — `limedl-native.rc` (icon, VERSIONINFO), compiled by
  `embed-resource` — so the duplicate section cannot occur. There is no custom
  manifest code to preserve.
- **`quick-xml` RUSTSEC-2026-0194 / RUSTSEC-2026-0195** — accepted advisories for
  `quick-xml 0.39.x`, pinned by `wayland-scanner 0.31.10` in the Slint/winit Linux
  dependency tree. The tree now resolves `wayland-scanner 0.31.11` →
  `quick-xml 0.41.0`, which is patched (`patched = [">= 0.41.0"]`), so `deny.toml`
  no longer ignores them and CI runs a plain `cargo audit`.
- **`winreg` `multiple-versions` warning** — previously came from `auto-launch` and
  `embed-resource`. `winreg` has been completely replaced by the official
  `windows-registry` crate in `crates/limedl-native`, eliminating the dependency
  entirely. Note that `winreg 0.56` is back as `embed-resource`'s own
  build-dependency (Windows build scripts only, never linked into the app), a
  single version — so the warning stays gone; `cargo deny` in the `supply-chain`
  job is what proves it.
