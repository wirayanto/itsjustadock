#![forbid(unsafe_code)]
//! Pure-Rust domain models, hexagonal ports, spring physics, Dock magnification
//! math, magnetic snap alignment solver, EDID topology fingerprinting, and
//! WCAG 2.1 luminance/contrast math for `ItsJustADock`.
//!
//! ## Clean Architecture Layers
//!
//! - [`domain`] — Entities, strongly-typed identifiers, value objects, errors, and
//!   hardware monitor topology keys.
//! - [`math`] — Pure deterministic solvers (spring physics, cubic-bezier easing,
//!   Dock magnification, magnetic snap alignment, and WCAG 2.1 color math).
//! - [`ports`] — Hexagonal boundary traits (`WindowHost`, `FileOps`, `IconProvider`,
//!   `SensorSource`, `HttpTransport`, `Clock`) isolating pure logic from OS adapters.
//!
//! This crate is strictly `#![forbid(unsafe_code)]` and compiles/tests
//! deterministically on both Linux and Windows (`x64` & `ARM64`).

pub mod domain;
pub mod math;
pub mod ports;

// Backward-compatible module path aliases so callers importing either
// `ijad_core::ports::*` or legacy `ijad_core::traits::*` remain source-compatible.
pub use domain::{error, geometry, monitor};
pub use math::{color, magnification, physics, snap};
pub use ports as traits;

pub use domain::{
    AccentSource, ColorMode, CoreError, CoreResult, DockId, DockLayerMode, DpiScale, EdgeInsetsDip,
    FileAttributes, FlavourId, GenerationId, HighContrastPalette, HotkeyBinding, HotkeyModifiers,
    MAX_DPI, MIN_DPI, ModuleKind, MonitorInfo, MonitorKey, MonitorTarget, OsAppearanceState,
    PointDip, RectDip, RectPx, ResolvedColorMode, STANDARD_DPI, ScreenEdge, SizeDip,
    TopologyFingerprint, VirtualDesktopGuid, VirtualDesktopScope, WidgetId, WindowId, ZoneId,
    resolve_monitor,
};
pub use math::{
    CubicBezier, DEFAULT_SETTLE_POSITION_EPSILON, DEFAULT_SETTLE_VELOCITY_EPSILON,
    DEFAULT_SNAP_THRESHOLD_DIP, DockMagnificationLayout, MagnificationConfig, MagnificationCurve,
    MagnificationItemLayout, Rgba8, SnapConfig, SnapGuide, SnapGuideKind, SnapGuideOrientation,
    SnapResult, SpringConfig, SpringState, WCAG_AA_LARGE_TEXT, WCAG_AA_NORMAL_TEXT,
    WCAG_AAA_NORMAL_TEXT, WcagLevel, best_contrasting_text, contrast_ratio, evaluate_wcag,
    item_scale, meets_wcag_aa_large, meets_wcag_aa_normal, meets_wcag_aaa_normal,
    relative_luminance, solve_dock_magnification, solve_magnetic_snap,
};
pub use ports::{
    Clock, DEFAULT_HTTP_TIMEOUT_MS, DEFAULT_MAX_HTTP_RESPONSE_BYTES, DeleteMode, FakeClock,
    FileEntry, FileOps, HttpRequest, HttpResponse, HttpTransport, IconBitmap, IconProvider,
    IconQuery, IconTarget, LaunchRequest, LaunchTarget, SensorSample, SensorSource, SensorTopic,
    SystemClock, WindowHost, WindowRole, WindowSpec, WindowZOrder,
};

/// Semantic crate version reported by the workspace.
pub const CRATE_VERSION: &str = env!("CARGO_PKG_VERSION");
