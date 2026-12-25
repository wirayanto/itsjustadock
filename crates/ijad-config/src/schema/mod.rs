//! Modular TOML configuration schemas (`v1`) split cleanly between local
//! never-synced state (`bootstrap.toml`, `runtime_state.toml`), portable
//! cloud/Git-synced files (`app.toml`, `theme.toml`, `docks.toml`,
//! `zones-rules.toml`, `widgets.toml`), and machine-local EDID topology
//! bindings (`machines/<machine_id>.toml`).

pub mod app;
pub mod bootstrap;
pub mod common;
pub mod docks;
pub mod machine;
pub mod runtime_state;
pub mod theme;
pub mod widgets;
pub mod zones;

pub use app::{
    AppConfig, FullscreenPauseConfig, FullscreenPauseScope, HotkeysConfig, ModulesConfig,
};
pub use bootstrap::{BootstrapConfig, ConfigPaths, MachineId, StorageMode};
pub use common::{
    APP_CONFIG_FILE_NAME, APP_DIR_NAME, BOOTSTRAP_FILE_NAME, CONFIG_SCHEMA_VERSION, ConfigFileKind,
    DOCKS_CONFIG_FILE_NAME, FLAVOURS_DIR_NAME, MACHINES_DIR_NAME, MAX_CONFIG_FILE_BYTES,
    PORTABLE_DATA_DIR, PORTABLE_FLAG_FILE, RUNTIME_STATE_FILE_NAME, THEME_CONFIG_FILE_NAME,
    WIDGETS_CONFIG_FILE_NAME, WIDGETS_DIR_NAME, ZONES_RULES_FILE_NAME,
};
pub use docks::{DockDefinition, DockItemConfig, DocksConfig, FolderStackSort, FolderStackView};
pub use machine::{
    DockPlacement, MachineLayoutConfig, TopologyLayout, WidgetPlacement, ZonePlacement,
};
pub use runtime_state::RuntimeStateConfig;
pub use theme::ThemeConfig;
pub use widgets::{ClockStyle, VisualizerStyle, WidgetDefinition, WidgetSpec, WidgetsConfig};
pub use zones::{
    ExplorerIconsMode, ZoneAutoRule, ZoneDefinition, ZoneItemKind, ZoneKind, ZoneSortBy,
    ZonesRulesConfig,
};

/// Complete, validated in-memory snapshot of all `ItsJustADock` configuration
/// files loaded by [`crate::storage::ConfigStore`].
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ConfigSnapshot {
    /// Local bootstrap configuration (`bootstrap.toml`).
    pub bootstrap: BootstrapConfig,
    /// Local runtime recovery state (`runtime_state.toml`).
    pub runtime_state: RuntimeStateConfig,
    /// Portable application settings (`app.toml`).
    pub app: AppConfig,
    /// Portable Layer-3 global Flavour overrides (`theme.toml`).
    pub theme: ThemeConfig,
    /// Portable Multi-Dock definitions (`docks.toml`).
    pub docks: DocksConfig,
    /// Portable Desktop Zones & auto-routing rules (`zones-rules.toml`).
    pub zones_rules: ZonesRulesConfig,
    /// Portable Widgets definitions (`widgets.toml`).
    pub widgets: WidgetsConfig,
    /// Machine-local EDID topology placements (`machines/<machine_id>.toml`).
    pub machine_layout: MachineLayoutConfig,
}
