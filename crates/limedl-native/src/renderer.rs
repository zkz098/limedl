//! Runtime detection and display label of the active Slint renderer.
//!
//! This crate compiles in two renderers via `Cargo.toml`: FemtoVG on OpenGL
//! (preferred) and Slint's software rasterizer (automatic fallback when GL
//! context initialization fails on RDP sessions, VMs, or broken drivers).
//!
//! Because fallback only occurs inside `i-slint-backend-winit` when the first
//! window is created (`show()`), [`active_name`] starts with the configured /
//! preferred renderer (`SLINT_BACKEND` or [`PREFERRED_NAME`]) and [`probe_window`]
//! probes the created window via [`slint::Window::set_rendering_notifier`] to
//! detect whether FemtoVG/OpenGL initialized (`RenderingSetup` with
//! `GraphicsAPI::NativeOpenGL`) or fell back to software (`Unsupported`).

use std::sync::atomic::{AtomicBool, AtomicU8, Ordering};

/// Preferred hardware-accelerated renderer compiled into this binary.
pub const PREFERRED_NAME: &str = "FemtoVG/OpenGL";
/// Software rasterizer selected explicitly (e.g. via `SLINT_BACKEND=winit-software`).
pub const SOFTWARE_NAME: &str = "Software";
/// Software rasterizer reached via automatic fallback after OpenGL init failure.
pub const SOFTWARE_FALLBACK_NAME: &str = "Software (fallback)";

const STATE_PENDING: u8 = 0;
const STATE_FEMTOVG_OPENGL: u8 = 1;
const STATE_SOFTWARE_FALLBACK: u8 = 2;
const STATE_SOFTWARE_EXPLICIT: u8 = 3;

static ACTIVE_STATE: AtomicU8 = AtomicU8::new(STATE_PENDING);
static PROBE_INSTALLED: AtomicBool = AtomicBool::new(false);

fn env_requests_software(backend_env: Option<&str>) -> bool {
    backend_env.is_some_and(|v| v.to_ascii_lowercase().contains("software"))
}

fn state_to_name(state: u8, env_software: bool) -> &'static str {
    match state {
        STATE_FEMTOVG_OPENGL => PREFERRED_NAME,
        STATE_SOFTWARE_FALLBACK => SOFTWARE_FALLBACK_NAME,
        STATE_SOFTWARE_EXPLICIT => SOFTWARE_NAME,
        _ if env_software => SOFTWARE_NAME,
        _ => PREFERRED_NAME,
    }
}

/// Returns the best known active renderer label for startup logs and the About tab.
pub fn active_name() -> &'static str {
    let state = ACTIVE_STATE.load(Ordering::Acquire);
    let env_sw = env_requests_software(std::env::var("SLINT_BACKEND").ok().as_deref());
    state_to_name(state, env_sw)
}

/// Probe a shown `slint::Window` once to confirm whether OpenGL initialized or
/// fell back to the software rasterizer, invoking `on_detected` when resolved.
pub fn probe_window(window: &slint::Window, on_detected: impl Fn(&'static str) + 'static) {
    use slint::winit_030::WinitWindowAccessor;

    // Only real desktop windows (winit backend) participate; the in-process
    // testing backend has no winit window and no graphics renderer.
    if window.with_winit_window(|_| ()).is_none() {
        return;
    }
    if PROBE_INSTALLED.swap(true, Ordering::AcqRel) {
        return;
    }

    let env_sw = env_requests_software(std::env::var("SLINT_BACKEND").ok().as_deref());
    let on_detected = std::sync::Arc::new(on_detected);
    let on_detected_cb = std::sync::Arc::clone(&on_detected);
    match window.set_rendering_notifier(move |state, graphics_api| {
        if matches!(state, slint::RenderingState::RenderingSetup) {
            let detected = match graphics_api {
                slint::GraphicsAPI::NativeOpenGL { .. } => STATE_FEMTOVG_OPENGL,
                _ => {
                    if env_sw {
                        STATE_SOFTWARE_EXPLICIT
                    } else {
                        STATE_SOFTWARE_FALLBACK
                    }
                }
            };
            let prev = ACTIVE_STATE.swap(detected, Ordering::AcqRel);
            if prev != detected {
                let name = state_to_name(detected, env_sw);
                tracing::info!("Slint 运行时图形渲染器已确认: {name}");
                on_detected_cb(name);
            }
        }
    }) {
        Ok(()) => {}
        Err(slint::SetRenderingNotifierError::Unsupported) => {
            let detected = if env_sw {
                STATE_SOFTWARE_EXPLICIT
            } else {
                STATE_SOFTWARE_FALLBACK
            };
            ACTIVE_STATE.store(detected, Ordering::Release);
            let name = state_to_name(detected, env_sw);
            if env_sw {
                tracing::info!("Slint 运行时图形渲染器已确认: {name}");
            } else {
                tracing::warn!("OpenGL 渲染器不可用，Slint 已回退至软件光栅化: {name}");
            }
            on_detected(name);
        }
        Err(slint::SetRenderingNotifierError::AlreadySet) | Err(_) => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn env_software_detection_matches_winit_software_variants() {
        assert!(!env_requests_software(None));
        assert!(!env_requests_software(Some("winit")));
        assert!(!env_requests_software(Some("winit-femtovg")));
        assert!(env_requests_software(Some("winit-software")));
        assert!(env_requests_software(Some("SOFTWARE")));
    }

    #[test]
    fn state_to_name_distinguishes_pending_gl_explicit_and_fallback() {
        assert_eq!(state_to_name(STATE_PENDING, false), PREFERRED_NAME);
        assert_eq!(state_to_name(STATE_PENDING, true), SOFTWARE_NAME);
        assert_eq!(state_to_name(STATE_FEMTOVG_OPENGL, false), PREFERRED_NAME);
        assert_eq!(
            state_to_name(STATE_SOFTWARE_FALLBACK, false),
            SOFTWARE_FALLBACK_NAME
        );
        assert_eq!(state_to_name(STATE_SOFTWARE_EXPLICIT, true), SOFTWARE_NAME);
    }
}
