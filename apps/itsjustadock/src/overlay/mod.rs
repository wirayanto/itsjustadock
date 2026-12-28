//! `--debug-overlay` Taffy wireframe & live runtime telemetry HUD (`P0-09`).

pub mod debug_hud;
#[cfg(windows)]
pub mod windows_hud;

pub use debug_hud::{
    DEBUG_HUD_HEIGHT_DIP, DEBUG_HUD_WIDTH_DIP, DebugOverlayFrame, DebugOverlayMetrics,
    build_debug_overlay_frame,
};
#[cfg(windows)]
pub use windows_hud::WindowsDebugOverlay;
