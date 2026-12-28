//! Localized System Tray menu model and command ID routing (`FR-CORE-03`).
//!
//! 100% pure-Rust and `#![forbid(unsafe_code)]`; produces declarative
//! [`ijad_win32::TrayMenuItem`] trees consumed by `ijad_win32::show_popup_menu`
//! on Windows 11 and tested directly in both `en-US` and `id-ID` on Linux & Windows.

use ijad_core::{FlavourId, ModuleKind};
use ijad_win32::TrayMenuItem;

use crate::i18n::Localizer;

/// Stable Win32 `TrackPopupMenuEx` command IDs (`101..=199`).
pub mod command_ids {
    /// Toggle Dock module.
    pub const TOGGLE_DOCK: u16 = 101;
    /// Toggle Desktop Zones module.
    pub const TOGGLE_ZONES: u16 = 102;
    /// Toggle Widgets module.
    pub const TOGGLE_WIDGETS: u16 = 103;

    /// Switch active Flavour to `Fluent`.
    pub const FLAVOUR_FLUENT: u16 = 110;
    /// Switch active Flavour to `Glass`.
    pub const FLAVOUR_GLASS: u16 = 111;
    /// Switch active Flavour to `Adwaita`.
    pub const FLAVOUR_ADWAITA: u16 = 112;
    /// Switch active Flavour to `Breeze`.
    pub const FLAVOUR_BREEZE: u16 = 113;

    /// Toggle Desktop Zones Quick-Hide visibility.
    pub const QUICK_HIDE_ZONES: u16 = 120;
    /// Force reload of TOML configuration files.
    pub const RELOAD_CONFIG: u16 = 121;
    /// Toggle the live `--debug-overlay` Taffy/metrics HUD.
    pub const TOGGLE_DEBUG_OVERLAY: u16 = 122;
    /// Open portable config directory in File Explorer.
    pub const OPEN_CONFIG_FOLDER: u16 = 123;
    /// Open local rolling logs directory in File Explorer.
    pub const OPEN_LOGS_FOLDER: u16 = 124;
    /// Launch or focus isolated `itsjustadock-settings.exe`.
    pub const OPEN_SETTINGS: u16 = 125;
    /// Gracefully shut down Core Runner.
    pub const EXIT: u16 = 199;
}

/// High-level action selected from the System Tray context menu.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TrayAction {
    /// Toggle a lazy feature module on or off.
    ToggleModule(ModuleKind),
    /// Switch the active global Multi-HIG Flavour live.
    SelectFlavour(FlavourId),
    /// Toggle Desktop Zones Quick-Hide visibility.
    QuickHideZones,
    /// Force reload of all configuration files from disk.
    ReloadConfig,
    /// Toggle `--debug-overlay` diagnostic HUD visibility.
    ToggleDebugOverlay,
    /// Open the active configuration folder in File Explorer.
    OpenConfigFolder,
    /// Open the local logs folder in File Explorer.
    OpenLogsFolder,
    /// Launch or focus the isolated WinUI 3 Settings UI process.
    OpenSettings,
    /// Exit the Core Runner cleanly.
    Exit,
}

impl TrayAction {
    /// Maps a [`TrayAction`] to its stable Win32 menu command ID (returns
    /// `None` only for custom non-builtin flavour IDs not assigned a static ID).
    #[must_use]
    pub fn command_id(&self) -> Option<u16> {
        match self {
            Self::ToggleModule(ModuleKind::Dock) => Some(command_ids::TOGGLE_DOCK),
            Self::ToggleModule(ModuleKind::Zones) => Some(command_ids::TOGGLE_ZONES),
            Self::ToggleModule(ModuleKind::Widgets) => Some(command_ids::TOGGLE_WIDGETS),
            Self::SelectFlavour(id) => match id.as_str() {
                "fluent" => Some(command_ids::FLAVOUR_FLUENT),
                "glass" => Some(command_ids::FLAVOUR_GLASS),
                "adwaita" => Some(command_ids::FLAVOUR_ADWAITA),
                "breeze" => Some(command_ids::FLAVOUR_BREEZE),
                _ => None,
            },
            Self::QuickHideZones => Some(command_ids::QUICK_HIDE_ZONES),
            Self::ReloadConfig => Some(command_ids::RELOAD_CONFIG),
            Self::ToggleDebugOverlay => Some(command_ids::TOGGLE_DEBUG_OVERLAY),
            Self::OpenConfigFolder => Some(command_ids::OPEN_CONFIG_FOLDER),
            Self::OpenLogsFolder => Some(command_ids::OPEN_LOGS_FOLDER),
            Self::OpenSettings => Some(command_ids::OPEN_SETTINGS),
            Self::Exit => Some(command_ids::EXIT),
        }
    }

    /// Decodes a Win32 `TrackPopupMenuEx` command ID back into a [`TrayAction`].
    #[must_use]
    pub fn from_command_id(id: u16) -> Option<Self> {
        match id {
            command_ids::TOGGLE_DOCK => Some(Self::ToggleModule(ModuleKind::Dock)),
            command_ids::TOGGLE_ZONES => Some(Self::ToggleModule(ModuleKind::Zones)),
            command_ids::TOGGLE_WIDGETS => Some(Self::ToggleModule(ModuleKind::Widgets)),
            command_ids::FLAVOUR_FLUENT => Some(Self::SelectFlavour(FlavourId::fluent())),
            command_ids::FLAVOUR_GLASS => Some(Self::SelectFlavour(FlavourId::glass())),
            command_ids::FLAVOUR_ADWAITA => Some(Self::SelectFlavour(FlavourId::adwaita())),
            command_ids::FLAVOUR_BREEZE => Some(Self::SelectFlavour(FlavourId::breeze())),
            command_ids::QUICK_HIDE_ZONES => Some(Self::QuickHideZones),
            command_ids::RELOAD_CONFIG => Some(Self::ReloadConfig),
            command_ids::TOGGLE_DEBUG_OVERLAY => Some(Self::ToggleDebugOverlay),
            command_ids::OPEN_CONFIG_FOLDER => Some(Self::OpenConfigFolder),
            command_ids::OPEN_LOGS_FOLDER => Some(Self::OpenLogsFolder),
            command_ids::OPEN_SETTINGS => Some(Self::OpenSettings),
            command_ids::EXIT => Some(Self::Exit),
            _ => None,
        }
    }
}

/// Snapshot of runtime toggles reflected as checkmarks/enabled states in the
/// System Tray popup menu.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TrayMenuState {
    /// Whether the Dock module is enabled.
    pub dock_enabled: bool,
    /// Whether the Desktop Zones module is enabled.
    pub zones_enabled: bool,
    /// Whether the Widgets module is enabled.
    pub widgets_enabled: bool,
    /// Whether Desktop Zones are currently quick-hidden.
    pub zones_quick_hidden: bool,
    /// Currently active Multi-HIG Flavour identifier.
    pub active_flavour: FlavourId,
    /// Whether the `--debug-overlay` HUD is currently visible.
    pub debug_overlay_enabled: bool,
}

/// Returns the localized System Tray hover tooltip (`en-US` / `id-ID`).
#[must_use]
pub fn tray_tooltip(fullscreen_paused: bool, l10n: &Localizer) -> String {
    if fullscreen_paused {
        l10n.text("tray-tooltip-paused")
    } else {
        l10n.text("tray-tooltip")
    }
}

/// Builds the complete localized System Tray context menu (`FR-CORE-03`) with
/// zero hardcoded UI strings.
#[must_use]
pub fn build_tray_menu(state: &TrayMenuState, l10n: &Localizer) -> Vec<TrayMenuItem> {
    let active = state.active_flavour.as_str();

    let modules_submenu = TrayMenuItem::submenu(
        l10n.text("tray-menu-modules"),
        vec![
            TrayMenuItem::checkable(
                command_ids::TOGGLE_DOCK,
                l10n.text("module-dock"),
                state.dock_enabled,
            ),
            TrayMenuItem::checkable(
                command_ids::TOGGLE_ZONES,
                l10n.text("module-zones"),
                state.zones_enabled,
            ),
            TrayMenuItem::checkable(
                command_ids::TOGGLE_WIDGETS,
                l10n.text("module-widgets"),
                state.widgets_enabled,
            ),
        ],
    );

    let flavours_submenu = TrayMenuItem::submenu(
        l10n.text("tray-menu-flavour"),
        vec![
            TrayMenuItem::checkable(
                command_ids::FLAVOUR_FLUENT,
                l10n.text("flavour-fluent"),
                active == "fluent",
            ),
            TrayMenuItem::checkable(
                command_ids::FLAVOUR_GLASS,
                l10n.text("flavour-glass"),
                active == "glass",
            ),
            TrayMenuItem::checkable(
                command_ids::FLAVOUR_ADWAITA,
                l10n.text("flavour-adwaita"),
                active == "adwaita",
            ),
            TrayMenuItem::checkable(
                command_ids::FLAVOUR_BREEZE,
                l10n.text("flavour-breeze"),
                active == "breeze",
            ),
        ],
    );

    vec![
        TrayMenuItem::action(
            command_ids::OPEN_SETTINGS,
            l10n.text("tray-menu-open-settings"),
        ),
        TrayMenuItem::Separator,
        modules_submenu,
        flavours_submenu,
        TrayMenuItem::Action {
            id: command_ids::QUICK_HIDE_ZONES,
            label: l10n.text("tray-menu-quick-hide-zones"),
            checked: state.zones_quick_hidden,
            enabled: state.zones_enabled,
        },
        TrayMenuItem::Separator,
        TrayMenuItem::checkable(
            command_ids::TOGGLE_DEBUG_OVERLAY,
            l10n.text("tray-menu-debug-overlay"),
            state.debug_overlay_enabled,
        ),
        TrayMenuItem::action(
            command_ids::RELOAD_CONFIG,
            l10n.text("tray-menu-reload-config"),
        ),
        TrayMenuItem::action(
            command_ids::OPEN_CONFIG_FOLDER,
            l10n.text("tray-menu-open-config-folder"),
        ),
        TrayMenuItem::action(
            command_ids::OPEN_LOGS_FOLDER,
            l10n.text("tray-menu-open-logs-folder"),
        ),
        TrayMenuItem::Separator,
        TrayMenuItem::action(command_ids::EXIT, l10n.text("tray-menu-exit")),
    ]
}
