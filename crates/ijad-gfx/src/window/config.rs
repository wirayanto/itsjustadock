//! Cross-platform overlay window configuration, Win32 style flag calculation,
//! and partial click-through hit-test policy (`TECHNICAL_DESIGN.md` Section 4.2,
//! `RESEARCH.md` Topic 43).

use ijad_core::{DpiScale, PointDip, RectDip, RectPx, WindowRole, WindowSpec, WindowZOrder};

/// `WS_POPUP` (`0x80000000`).
pub const WIN32_WS_POPUP: u32 = 0x8000_0000;
/// `WS_EX_TRANSPARENT` (`0x00000020`).
pub const WIN32_WS_EX_TRANSPARENT: u32 = 0x0000_0020;
/// `WS_EX_TOPMOST` (`0x00000008`).
pub const WIN32_WS_EX_TOPMOST: u32 = 0x0000_0008;
/// `WS_EX_TOOLWINDOW` (`0x00000080`).
pub const WIN32_WS_EX_TOOLWINDOW: u32 = 0x0000_0080;
/// `WS_EX_NOACTIVATE` (`0x08000000`).
pub const WIN32_WS_EX_NOACTIVATE: u32 = 0x0800_0000;
/// `WS_EX_NOREDIRECTIONBITMAP` (`0x00200000`) — mandatory for DirectComposition
/// per-pixel transparency without GDI redirection surfaces.
pub const WIN32_WS_EX_NOREDIRECTIONBITMAP: u32 = 0x0020_0000;
/// `DWMWA_USE_HOSTBACKDROPBRUSH` (`17`) — mandatory Windows 11 unfocused backdrop
/// attribute (`AGENTS.md` Hard Never-Do #5).
pub const WIN32_DWMWA_USE_HOSTBACKDROPBRUSH: u32 = 17;

/// Cross-platform hit-test decision returned for `WM_NCHITTEST`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum HitTestDecision {
    /// Point falls inside an interactive region (`HTCLIENT`).
    Client,
    /// Point falls outside interactive regions and passes clicks through to the
    /// window behind (`HTTRANSPARENT`), e.g., Dock zoom headroom or full click-through lock.
    Transparent,
}

/// Active hit-test policy for a `WS_EX_NOREDIRECTIONBITMAP` overlay window.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct HitTestPolicy {
    /// When `true`, every point returns [`HitTestDecision::Transparent`] (full click-through lock).
    pub click_through: bool,
    /// Interactive rectangles in window-local DIPs. When empty and `click_through == false`,
    /// the entire window client area responds as [`HitTestDecision::Client`].
    pub regions_dip: Vec<RectDip>,
}

impl HitTestPolicy {
    /// Evaluates whether a window-local DIP coordinate hits an interactive region.
    #[must_use]
    pub fn evaluate_dip(&self, point: PointDip) -> HitTestDecision {
        if self.click_through {
            return HitTestDecision::Transparent;
        }
        if self.regions_dip.is_empty() {
            return HitTestDecision::Client;
        }
        if self
            .regions_dip
            .iter()
            .any(|region| region.contains_point(point))
        {
            HitTestDecision::Client
        } else {
            HitTestDecision::Transparent
        }
    }

    /// Evaluates a window-local physical pixel coordinate at `dpi`.
    #[must_use]
    pub fn evaluate_px(&self, x_px: i32, y_px: i32, dpi: DpiScale) -> HitTestDecision {
        let point = PointDip::new(dpi.px_to_dip(x_px), dpi.px_to_dip(y_px));
        self.evaluate_dip(point)
    }
}

/// Computed Win32 window style and extended style flags for an overlay window.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct OverlayWindowStyles {
    /// Standard `WS_*` style mask (`WS_POPUP`).
    pub style: u32,
    /// Extended `WS_EX_*` style mask (always includes `WS_EX_NOREDIRECTIONBITMAP | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE`).
    pub ex_style: u32,
}

/// Creation descriptor for a dual-layer `WS_EX_NOREDIRECTIONBITMAP` overlay HWND.
#[derive(Debug, Clone, PartialEq)]
pub struct OverlayWindowConfig {
    /// Accessibility / debug window title.
    pub title: String,
    /// High-level overlay role (`Overlay`, `EdgeTrigger`, `Popup`).
    pub role: WindowRole,
    /// Initial physical pixel bounds.
    pub bounds_px: RectPx,
    /// Initial Z-order (`Topmost`, `Bottom`, `Above`).
    pub z_order: WindowZOrder,
    /// Full click-through toggle (`WS_EX_TRANSPARENT`).
    pub click_through: bool,
    /// Whether to show immediately via `SW_SHOWNOACTIVATE` without stealing focus.
    pub visible: bool,
    /// Whether to enable `DWMWA_USE_HOSTBACKDROPBRUSH = 17` on creation (default `true`).
    pub enable_host_backdrop_attribute: bool,
}

impl OverlayWindowConfig {
    /// Builds an [`OverlayWindowConfig`] from an `ijad_core::WindowSpec`.
    #[must_use]
    pub fn from_window_spec(spec: &WindowSpec) -> Self {
        Self {
            title: spec.title.clone(),
            role: spec.role,
            bounds_px: spec.bounds_px,
            z_order: spec.z_order,
            click_through: spec.click_through,
            visible: spec.visible,
            enable_host_backdrop_attribute: spec.role != WindowRole::EdgeTrigger,
        }
    }

    /// Computes the exact Win32 `WS_*` and `WS_EX_*` flags guaranteeing
    /// `WS_EX_NOREDIRECTIONBITMAP | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE`.
    #[must_use]
    pub const fn compute_styles(&self) -> OverlayWindowStyles {
        let mut ex_style =
            WIN32_WS_EX_NOREDIRECTIONBITMAP | WIN32_WS_EX_TOOLWINDOW | WIN32_WS_EX_NOACTIVATE;
        if matches!(self.z_order, WindowZOrder::Topmost) {
            ex_style |= WIN32_WS_EX_TOPMOST;
        }
        if self.click_through {
            ex_style |= WIN32_WS_EX_TRANSPARENT;
        }
        OverlayWindowStyles {
            style: WIN32_WS_POPUP,
            ex_style,
        }
    }
}
