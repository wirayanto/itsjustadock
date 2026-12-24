#![forbid(unsafe_code)]
//! Pure-Rust domain models, hexagonal ports, spring physics, Dock magnification
//! math, magnetic snap alignment solver, EDID topology fingerprinting, and
//! WCAG 2.1 luminance/contrast math for `ItsJustADock`.
//!
//! This crate is strictly `#![forbid(unsafe_code)]` and compiles/tests
//! deterministically on both Linux and Windows (`x64` & `ARM64`).

pub mod color;
pub mod domain;
pub mod error;
pub mod geometry;
pub mod magnification;
pub mod monitor;
pub mod physics;
pub mod snap;
pub mod traits;

pub use color::{
    Rgba8, WCAG_AA_LARGE_TEXT, WCAG_AA_NORMAL_TEXT, WCAG_AAA_NORMAL_TEXT, WcagLevel,
    best_contrasting_text, contrast_ratio, evaluate_wcag, meets_wcag_aa_large,
    meets_wcag_aa_normal, meets_wcag_aaa_normal, relative_luminance,
};
pub use domain::{
    AccentSource, ColorMode, DockId, DockLayerMode, FileAttributes, FlavourId, GenerationId,
    HighContrastPalette, HotkeyBinding, HotkeyModifiers, ModuleKind, OsAppearanceState,
    ResolvedColorMode, VirtualDesktopGuid, VirtualDesktopScope, WidgetId, WindowId, ZoneId,
};
pub use error::{CoreError, CoreResult};
pub use geometry::{
    DpiScale, EdgeInsetsDip, MAX_DPI, MIN_DPI, PointDip, RectDip, RectPx, STANDARD_DPI, ScreenEdge,
    SizeDip,
};
pub use magnification::{
    DockMagnificationLayout, MagnificationConfig, MagnificationCurve, MagnificationItemLayout,
    item_scale, solve_dock_magnification,
};
pub use monitor::{MonitorInfo, MonitorKey, MonitorTarget, TopologyFingerprint, resolve_monitor};
pub use physics::{
    CubicBezier, DEFAULT_SETTLE_POSITION_EPSILON, DEFAULT_SETTLE_VELOCITY_EPSILON, SpringConfig,
    SpringState,
};
pub use snap::{
    DEFAULT_SNAP_THRESHOLD_DIP, SnapConfig, SnapGuide, SnapGuideKind, SnapGuideOrientation,
    SnapResult, solve_magnetic_snap,
};
pub use traits::{
    Clock, DEFAULT_HTTP_TIMEOUT_MS, DEFAULT_MAX_HTTP_RESPONSE_BYTES, DeleteMode, FakeClock,
    FileEntry, FileOps, HttpRequest, HttpResponse, HttpTransport, IconBitmap, IconProvider,
    IconQuery, IconTarget, LaunchRequest, LaunchTarget, SensorSample, SensorSource, SensorTopic,
    SystemClock, WindowHost, WindowRole, WindowSpec, WindowZOrder,
};

/// Semantic crate version reported by the workspace.
pub const CRATE_VERSION: &str = env!("CARGO_PKG_VERSION");
