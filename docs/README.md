# limedl operational docs

This directory holds hand-maintained **runbooks** — procedures, operational
contracts and known-issue notes.

| Runbook | Use it when |
| --- | --- |
| [ci-operations.md](ci-operations.md) | Adding or renaming a CI job, touching cache / RUSTFLAGS, or debugging build-time |
| [update-signing-key.md](update-signing-key.md) | Rotating `sigilup` self-update signing keys (Ed25519 + Post-Quantum ML-DSA-65), or investigating update-signature failures |
| [troubleshooting.md](troubleshooting.md) | A download gets `403` from a mirror, or a warning looks like a regression |
| [desktop-build-and-packaging.md](desktop-build-and-packaging.md) | Building or packaging the desktop client on Linux; rfd / tray / GTK / fontconfig questions |
| [manual-smoke-testing.md](manual-smoke-testing.md) | Running the desktop app by hand or driving it with the MCP server |
| [windows-hidpi-window-sizing.md](windows-hidpi-window-sizing.md) | A window opens larger than the screen or the UI is clipped on a scaled Windows display; changing window geometry, DPI handling or the `.slint` window minimum |
| [server-daemon.md](server-daemon.md) | Deploying the headless `limedl-server` daemon (NAS / 软路由), reverse-proxy TLS, systemd |
| [i18n.md](i18n.md) | Adding or changing a user-visible string (Slint `@tr` or Rust `i18n::tr`), or regenerating the Rust translation catalog |
| [aria2-interop-testing.md](aria2-interop-testing.md) | Changing the aria2 RPC surface, adding a client-shape fixture, or running the aria2 oracle |
| [test-regression-notes.md](test-regression-notes.md) | Adding BT / logging / settings-form tests; regression history |
