//! Shared schema constants, canonical filenames, and [`ConfigFileKind`]
//! leaf definitions (zero sibling schema dependencies).

/// Current supported configuration schema version (`v1`).
pub const CONFIG_SCHEMA_VERSION: u32 = 1;

/// Safety cap for any single TOML configuration file read from disk (`2 MiB`).
pub const MAX_CONFIG_FILE_BYTES: usize = 2 * 1024 * 1024;

/// Application directory name under `%LOCALAPPDATA%` / `%APPDATA%`.
pub const APP_DIR_NAME: &str = "ItsJustADock";

/// Sentinel file placed beside `itsjustadock.exe` to activate Portable Mode.
pub const PORTABLE_FLAG_FILE: &str = "portable.flag";

/// Subdirectory beside the executable used for all data in Portable Mode.
pub const PORTABLE_DATA_DIR: &str = "data";

/// Filename for the never-synced local bootstrap descriptor.
pub const BOOTSTRAP_FILE_NAME: &str = "bootstrap.toml";

/// Filename for local non-synced runtime recovery state (`explorer_icons_hidden_by_app`).
pub const RUNTIME_STATE_FILE_NAME: &str = "runtime_state.toml";

/// Filename for portable application settings.
pub const APP_CONFIG_FILE_NAME: &str = "app.toml";

/// Filename for portable Layer-3 global Flavour overrides.
pub const THEME_CONFIG_FILE_NAME: &str = "theme.toml";

/// Filename for portable logical multi-dock definitions.
pub const DOCKS_CONFIG_FILE_NAME: &str = "docks.toml";

/// Filename for portable Desktop Zone & Folder Portal auto-routing rules.
pub const ZONES_RULES_FILE_NAME: &str = "zones-rules.toml";

/// Filename for portable built-in and Luau widget definitions.
pub const WIDGETS_CONFIG_FILE_NAME: &str = "widgets.toml";

/// Subdirectory inside `sync_root` storing per-machine EDID layout files.
pub const MACHINES_DIR_NAME: &str = "machines";

/// Subdirectory inside `sync_root` storing user-imported `.ijadflavour` packs.
pub const FLAVOURS_DIR_NAME: &str = "flavours";

/// Subdirectory inside `sync_root` storing user-installed Luau widgets.
pub const WIDGETS_DIR_NAME: &str = "widgets";

/// Enumerates every logical configuration file managed by `ijad-config`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ConfigFileKind {
    /// Local never-synced `bootstrap.toml`.
    Bootstrap,
    /// Local never-synced `runtime_state.toml`.
    RuntimeState,
    /// Portable `app.toml`.
    App,
    /// Portable `theme.toml` (Layer-3 global Flavour overrides).
    Theme,
    /// Portable `docks.toml` (Multi-Dock logical definitions).
    Docks,
    /// Portable `zones-rules.toml` (Desktop Zones & Folder Portals).
    ZonesRules,
    /// Portable `widgets.toml` (8 built-in + Luau widget definitions).
    Widgets,
    /// Machine-local `machines/<machine_id>.toml` (EDID topology bindings).
    MachineLayout,
}

impl ConfigFileKind {
    /// All managed configuration file kinds in canonical initialization order.
    pub const ALL: [Self; 8] = [
        Self::Bootstrap,
        Self::RuntimeState,
        Self::App,
        Self::Theme,
        Self::Docks,
        Self::ZonesRules,
        Self::Widgets,
        Self::MachineLayout,
    ];

    /// Subset of configuration files located inside `<sync_root>` (watched for
    /// hot-reload).
    pub const SYNCED_AND_MACHINE: [Self; 6] = [
        Self::App,
        Self::Theme,
        Self::Docks,
        Self::ZonesRules,
        Self::Widgets,
        Self::MachineLayout,
    ];

    /// Returns `true` if this file lives inside `<sync_root>` and is safe for
    /// Cloud Folder / Git sync.
    #[must_use]
    pub const fn is_in_sync_root(self) -> bool {
        !matches!(self, Self::Bootstrap | Self::RuntimeState)
    }

    /// Short canonical display label used in logs and diagnostics.
    #[must_use]
    pub const fn display_name(self) -> &'static str {
        match self {
            Self::Bootstrap => BOOTSTRAP_FILE_NAME,
            Self::RuntimeState => RUNTIME_STATE_FILE_NAME,
            Self::App => APP_CONFIG_FILE_NAME,
            Self::Theme => THEME_CONFIG_FILE_NAME,
            Self::Docks => DOCKS_CONFIG_FILE_NAME,
            Self::ZonesRules => ZONES_RULES_FILE_NAME,
            Self::Widgets => WIDGETS_CONFIG_FILE_NAME,
            Self::MachineLayout => "machines/<machine_id>.toml",
        }
    }
}
