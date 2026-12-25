//! Portable application configuration schema (`app.toml`,
//! `TECHNICAL_DESIGN.md` Section 7.2).

use std::path::PathBuf;

use ijad_core::{AccentSource, ColorMode, FlavourId, HotkeyBinding};
use serde::{Deserialize, Serialize};

use crate::error::{ConfigError, ConfigResult};
use crate::schema::common::{APP_CONFIG_FILE_NAME, CONFIG_SCHEMA_VERSION};

/// Enabled state for the 3 lazy-loaded feature modules (`FR-CORE-01`, `FR-CORE-02`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct ModulesConfig {
    /// Multi-monitor independent Dock (enabled by default).
    #[serde(default = "default_true")]
    pub dock: bool,
    /// Out-of-process Desktop Zones (disabled by default until explicit user opt-in).
    #[serde(default)]
    pub zones: bool,
    /// Built-in & Luau Desktop Widgets (enabled by default).
    #[serde(default = "default_true")]
    pub widgets: bool,
}

impl Default for ModulesConfig {
    fn default() -> Self {
        Self {
            dock: true,
            zones: false,
            widgets: true,
        }
    }
}

/// Scope of Hybrid Fullscreen Auto-Pause (`FR-CORE-04`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FullscreenPauseScope {
    /// Pause animations/sensors only on the monitor displaying the fullscreen app.
    #[default]
    PerMonitor,
    /// Pause across all monitors when any monitor enters fullscreen.
    AllMonitors,
}

/// Hybrid Per-Monitor Fullscreen Auto-Pause configuration.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FullscreenPauseConfig {
    /// Master toggle for automatic fullscreen pause (`true` by default).
    #[serde(default = "default_true")]
    pub enabled: bool,
    /// Whether fullscreen pauses only the affected monitor or all monitors.
    #[serde(default)]
    pub scope: FullscreenPauseScope,
    /// Executable filenames (case-insensitive, e.g., `"obs64.exe"`) excluded
    /// from triggering fullscreen auto-pause.
    #[serde(default)]
    pub whitelist_exes: Vec<String>,
}

impl Default for FullscreenPauseConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            scope: FullscreenPauseScope::PerMonitor,
            whitelist_exes: Vec::new(),
        }
    }
}

/// Zero-hook global hotkey chords registered via Win32 `RegisterHotKey`
/// (`FR-CORE-05`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HotkeysConfig {
    /// Show/hide active Dock(s). Default: `"Win+Alt+D"`.
    #[serde(default = "default_toggle_dock_hotkey")]
    pub toggle_dock: String,
    /// Toggle Quick-Hide on Desktop Zones. Default: `"Win+Alt+Z"`.
    #[serde(default = "default_quick_hide_zones_hotkey")]
    pub quick_hide_zones: String,
    /// Launch or focus the isolated Settings UI. Default: `"Win+Alt+Comma"`.
    #[serde(default = "default_open_settings_hotkey")]
    pub open_settings: String,
}

impl Default for HotkeysConfig {
    fn default() -> Self {
        Self {
            toggle_dock: default_toggle_dock_hotkey(),
            quick_hide_zones: default_quick_hide_zones_hotkey(),
            open_settings: default_open_settings_hotkey(),
        }
    }
}

impl HotkeysConfig {
    /// Validates all non-empty configured hotkey chords via [`HotkeyBinding::parse`].
    pub fn validate(&self) -> ConfigResult<()> {
        for (field, chord) in [
            ("hotkeys.toggle_dock", self.toggle_dock.as_str()),
            ("hotkeys.quick_hide_zones", self.quick_hide_zones.as_str()),
            ("hotkeys.open_settings", self.open_settings.as_str()),
        ] {
            if !chord.trim().is_empty() {
                HotkeyBinding::parse(chord).map_err(|err| ConfigError::Validation {
                    field,
                    reason: err.to_string(),
                })?;
            }
        }
        Ok(())
    }
}

/// Portable top-level application configuration (`<sync_root>/app.toml`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AppConfig {
    /// Configuration schema version (`1`).
    #[serde(default = "default_schema_version")]
    pub schema_version: u32,
    /// Preferred UI locale (`"auto"`, `"en-US"`, or `"id-ID"`).
    #[serde(default = "default_locale")]
    pub locale: String,
    /// Active Multi-HIG Desktop Flavour identifier (`fluent`, `glass`,
    /// `adwaita`, `breeze`, or a validated custom flavour slug).
    #[serde(default)]
    pub active_flavour: FlavourId,
    /// Dark/Light/Auto theme mode preference.
    #[serde(default)]
    pub color_mode: ColorMode,
    /// Accent color resolution policy (`FollowWindows`, `FlavourNative`, `Custom`).
    #[serde(default)]
    pub accent_source: AccentSource,
    /// Independent feature module enablement flags.
    #[serde(default)]
    pub modules: ModulesConfig,
    /// Fullscreen auto-pause behavior and executable whitelist.
    #[serde(default)]
    pub fullscreen_pause: FullscreenPauseConfig,
    /// Global Win32 `RegisterHotKey` chord bindings.
    #[serde(default)]
    pub hotkeys: HotkeysConfig,
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            schema_version: CONFIG_SCHEMA_VERSION,
            locale: default_locale(),
            active_flavour: FlavourId::fluent(),
            color_mode: ColorMode::Auto,
            accent_source: AccentSource::FollowWindows,
            modules: ModulesConfig::default(),
            fullscreen_pause: FullscreenPauseConfig::default(),
            hotkeys: HotkeysConfig::default(),
        }
    }
}

impl AppConfig {
    /// Validates `schema_version`, `locale`, `active_flavour`, and `hotkeys`.
    pub fn validate(&self) -> ConfigResult<()> {
        if self.schema_version != CONFIG_SCHEMA_VERSION {
            return Err(ConfigError::UnsupportedSchemaVersion {
                path: PathBuf::from(APP_CONFIG_FILE_NAME),
                found: self.schema_version,
                max_supported: CONFIG_SCHEMA_VERSION,
            });
        }

        let trimmed_locale = self.locale.trim();
        let valid_locale = trimmed_locale.eq_ignore_ascii_case("auto")
            || (!trimmed_locale.is_empty()
                && trimmed_locale.len() <= 35
                && trimmed_locale
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || c == '-'));
        if !valid_locale {
            return Err(ConfigError::Validation {
                field: "locale",
                reason: format!("invalid locale tag `{}`", self.locale),
            });
        }

        let _ = FlavourId::new(self.active_flavour.as_str()).map_err(|err| {
            ConfigError::Validation {
                field: "active_flavour",
                reason: err.to_string(),
            }
        })?;

        self.hotkeys.validate()?;
        Ok(())
    }
}

const fn default_schema_version() -> u32 {
    CONFIG_SCHEMA_VERSION
}

const fn default_true() -> bool {
    true
}

fn default_locale() -> String {
    "auto".to_owned()
}

fn default_toggle_dock_hotkey() -> String {
    "Win+Alt+D".to_owned()
}

fn default_quick_hide_zones_hotkey() -> String {
    "Win+Alt+Z".to_owned()
}

fn default_open_settings_hotkey() -> String {
    "Win+Alt+Comma".to_owned()
}
