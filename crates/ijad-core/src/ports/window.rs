//! Hexagonal port abstracting native Win32 windowing, display topology,
//! virtual desktop status, and reactive OS appearance queries.

use serde::{Deserialize, Serialize};

use crate::domain::error::CoreResult;
use crate::domain::geometry::RectPx;
use crate::domain::model::{OsAppearanceState, VirtualDesktopGuid, WindowId};
use crate::domain::monitor::MonitorInfo;

/// High-level overlay window role requested by Dock, Zones, or Widgets.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WindowRole {
    /// Layered / `WS_EX_NOREDIRECTIONBITMAP` Dock, Zone, or Widget overlay.
    Overlay,
    /// Invisible 2 px Edge Trigger HWND for zero-hook auto-hide reveal.
    EdgeTrigger,
    /// Floating popup surface (Folder Stack, window switcher, tooltip).
    Popup,
}

/// Desired Z-order placement relative to normal Windows applications.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WindowZOrder {
    /// Floating above normal windows (`HWND_TOPMOST`).
    Topmost,
    /// Anchored beneath normal windows (`HWND_BOTTOM`) for Zones/Widgets.
    Bottom,
    /// Placed immediately above a specific window (e.g., `Progman`/`WorkerW` on `Win + D`).
    Above(WindowId),
}

/// Creation descriptor passed to [`WindowHost::create_window`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WindowSpec {
    /// Debug / accessibility title.
    pub title: String,
    /// Overlay window role.
    pub role: WindowRole,
    /// Initial physical pixel bounds.
    pub bounds_px: RectPx,
    /// Initial Z-order placement.
    pub z_order: WindowZOrder,
    /// Whether the window starts hidden from mouse hit-testing (`WS_EX_TRANSPARENT`).
    pub click_through: bool,
    /// Whether the window should be shown immediately without stealing focus.
    pub visible: bool,
}

/// Hexagonal port abstracting native Win32 windowing, display topology,
/// virtual desktop status, and OS appearance queries.
pub trait WindowHost: Send {
    /// Creates a new top-level overlay window.
    fn create_window(&mut self, spec: &WindowSpec) -> CoreResult<WindowId>;

    /// Destroys an existing overlay window and releases its OS resources.
    fn destroy_window(&mut self, id: WindowId) -> CoreResult<()>;

    /// Updates physical pixel bounds for an overlay window.
    fn set_bounds(&mut self, id: WindowId, bounds: RectPx) -> CoreResult<()>;

    /// Shows or hides an overlay window without activating it (`SW_SHOWNOACTIVATE`).
    fn set_visible(&mut self, id: WindowId, visible: bool) -> CoreResult<()>;

    /// Updates window Z-order (e.g., `HWND_BOTTOM`, `HWND_TOPMOST`, or `Win + D` re-anchor).
    fn set_z_order(&mut self, id: WindowId, z_order: WindowZOrder) -> CoreResult<()>;

    /// Toggles full click-through (`WS_EX_TRANSPARENT`).
    fn set_click_through(&mut self, id: WindowId, enabled: bool) -> CoreResult<()>;

    /// Queries currently active physical monitors with EDID-backed hardware keys.
    fn monitors(&self) -> CoreResult<Vec<MonitorInfo>>;

    /// Queries the active Windows 11 Virtual Desktop GUID, if available.
    fn current_virtual_desktop(&self) -> CoreResult<Option<VirtualDesktopGuid>>;

    /// Queries reactive OS dark/light, accent, high-contrast, motion, and power state.
    fn os_appearance(&self) -> CoreResult<OsAppearanceState>;
}
