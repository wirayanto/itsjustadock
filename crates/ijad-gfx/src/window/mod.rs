//! Overlay HWND configuration, `WM_NCHITTEST` partial click-through policy,
//! and audited RAII `WS_EX_NOREDIRECTIONBITMAP` Windows overlay host.

mod config;
#[cfg(windows)]
mod overlay;

pub use config::{
    HitTestDecision, HitTestPolicy, OverlayWindowConfig, OverlayWindowStyles,
    WIN32_DWMWA_USE_HOSTBACKDROPBRUSH, WIN32_WS_EX_NOACTIVATE, WIN32_WS_EX_NOREDIRECTIONBITMAP,
    WIN32_WS_EX_TOOLWINDOW, WIN32_WS_EX_TOPMOST, WIN32_WS_EX_TRANSPARENT, WIN32_WS_POPUP,
};
#[cfg(windows)]
pub use overlay::{ComposedOverlayWindow, OverlayWindow, dwm_flush};
