//! Core domain layer: entities, strongly-typed identifiers, value objects,
//! hardware monitor topology keys, and unified domain errors.

pub mod error;
pub mod geometry;
pub mod model;
pub mod monitor;

pub use error::{CoreError, CoreResult};
pub use geometry::{
    DpiScale, EdgeInsetsDip, MAX_DPI, MIN_DPI, PointDip, RectDip, RectPx, STANDARD_DPI, ScreenEdge,
    SizeDip,
};
pub use model::{
    AccentSource, ColorMode, DockId, DockLayerMode, FileAttributes, FlavourId, GenerationId,
    HighContrastPalette, HotkeyBinding, HotkeyModifiers, ModuleKind, OsAppearanceState,
    ResolvedColorMode, VirtualDesktopGuid, VirtualDesktopScope, WidgetId, WindowId, ZoneId,
};
pub use monitor::{MonitorInfo, MonitorKey, MonitorTarget, TopologyFingerprint, resolve_monitor};
