//! Portable Desktop Zones & Folder Portals rules schema (`zones-rules.toml`,
//! `TECHNICAL_DESIGN.md` Section 7.1 & `PRD.md` `FR-ZONES`).

use std::collections::HashSet;
use std::path::PathBuf;

use ijad_core::ZoneId;
use ijad_flavour::ThemeOverrides;
use serde::{Deserialize, Serialize};

use crate::error::{ConfigError, ConfigResult};
use crate::schema::common::{CONFIG_SCHEMA_VERSION, ZONES_RULES_FILE_NAME};

/// Controls whether Desktop Zones hides Windows Explorer's native desktop icons
/// (`FR-ZONES-01`, `FR-CORE-02`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ExplorerIconsMode {
    /// Safe default: leave native Explorer desktop icons visible and show only
    /// Folder Portals unless the user explicitly opts in.
    #[default]
    PortalsOnly,
    /// Full Desktop Mode: reversibly hide native Explorer desktop icons via
    /// `WM_COMMAND 0x7402` and display merged Desktop + Public Desktop Zones.
    FullDesktop,
}

/// Kind of Desktop Zone container.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ZoneKind {
    /// Virtual container organizing merged User Desktop + Public Desktop items.
    #[default]
    Desktop,
    /// Live Folder Portal mirroring an arbitrary local or network directory.
    Portal,
}

/// High-level item category predicate for Auto-Routing Rules (`FR-ZONES-05`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ZoneItemKind {
    /// Directory / folder entry.
    Folder,
    /// Windows shortcut (`.lnk`, `.url`).
    Shortcut,
    /// Executable binary (`.exe`, `.msi`, `.bat`, `.cmd`, `.ps1`).
    Executable,
    /// Image file.
    Image,
    /// Document / office / PDF / text file.
    Document,
    /// Compressed archive (`.zip`, `.7z`, `.rar`, `.tar`, etc.).
    Archive,
    /// Audio file.
    Audio,
    /// Video file.
    Video,
}

/// File sort criterion inside a Zone card.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ZoneSortBy {
    /// Alphabetical filename sort.
    #[default]
    Name,
    /// Last-modified timestamp sort.
    Modified,
    /// File extension / type sort.
    Type,
    /// File byte size sort.
    Size,
}

/// Ordered first-match-wins Auto-Routing rule for Desktop Zones (`globset`
/// evaluated in `ijad-zones`).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ZoneAutoRule {
    /// Case-insensitive file extensions without leading dot (e.g., `["pdf", "docx"]`).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub extensions: Vec<String>,
    /// `globset`-compatible filename glob patterns (e.g., `["Screenshot_*.png"]`).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub globs: Vec<String>,
    /// Semantic item categories (`folder`, `shortcut`, `image`, etc.).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub item_kinds: Vec<ZoneItemKind>,
}

/// Logical Desktop Zone or Folder Portal definition (`[[zones]]`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ZoneDefinition {
    /// Stable logical Zone identifier (e.g., `"documents"`, `"work-portal"`).
    pub id: ZoneId,
    /// Display title rendered in the Zone header bar.
    pub title: String,
    /// Desktop grouping zone vs live Folder Portal.
    #[serde(default)]
    pub kind: ZoneKind,
    /// Backing directory path for [`ZoneKind::Portal`] zones.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub portal_path: Option<String>,
    /// Whether unmatched desktop items route into this Zone (at most one
    /// Desktop zone may be catch-all).
    #[serde(default)]
    pub catch_all: bool,
    /// Ordered auto-routing rules evaluated first-match-wins.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub auto_rules: Vec<ZoneAutoRule>,
    /// Filenames manually pinned to this Zone (overrides auto-routing rules).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub manual_overrides: Vec<String>,
    /// Active item sort criterion.
    #[serde(default)]
    pub sort_by: ZoneSortBy,
    /// Reverse sort direction when `true`.
    #[serde(default)]
    pub sort_descending: bool,
    /// Optional Layer-4 per-Zone Flavour overrides.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub theme_overrides: Option<ThemeOverrides>,
}

/// Portable Desktop Zones & Auto-Routing Rules file (`<sync_root>/zones-rules.toml`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ZonesRulesConfig {
    /// Configuration schema version (`1`).
    #[serde(default = "default_schema_version")]
    pub schema_version: u32,
    /// Whether native Explorer desktop icons are hidden (`portals_only` default).
    #[serde(default)]
    pub explorer_icons_mode: ExplorerIconsMode,
    /// Opt-in mouse-button-only `Raw Input` (`WM_INPUT`) desktop wallpaper
    /// double-click Quick-Hide (`false` by default).
    #[serde(default)]
    pub quick_hide_raw_input: bool,
    /// Logical Desktop Zones and Folder Portals (`[[zones]]`).
    #[serde(default)]
    pub zones: Vec<ZoneDefinition>,
}

impl Default for ZonesRulesConfig {
    fn default() -> Self {
        Self {
            schema_version: CONFIG_SCHEMA_VERSION,
            explorer_icons_mode: ExplorerIconsMode::PortalsOnly,
            quick_hide_raw_input: false,
            zones: vec![ZoneDefinition {
                id: ZoneId("desktop-general".to_owned()),
                title: "Desktop".to_owned(),
                kind: ZoneKind::Desktop,
                portal_path: None,
                catch_all: true,
                auto_rules: Vec::new(),
                manual_overrides: Vec::new(),
                sort_by: ZoneSortBy::Name,
                sort_descending: false,
                theme_overrides: None,
            }],
        }
    }
}

impl ZonesRulesConfig {
    /// Validates `schema_version`, unique non-empty `ZoneId`s, Portal backing
    /// paths, and single catch-all Desktop Zone invariant.
    pub fn validate(&self) -> ConfigResult<()> {
        if self.schema_version != CONFIG_SCHEMA_VERSION {
            return Err(ConfigError::UnsupportedSchemaVersion {
                path: PathBuf::from(ZONES_RULES_FILE_NAME),
                found: self.schema_version,
                max_supported: CONFIG_SCHEMA_VERSION,
            });
        }

        let mut ids: HashSet<&str> = HashSet::with_capacity(self.zones.len());
        let mut catch_all_count = 0usize;

        for zone in &self.zones {
            let id = zone.id.0.trim();
            if id.is_empty() {
                return Err(ConfigError::Validation {
                    field: "zones.id",
                    reason: "zone id must not be empty".to_owned(),
                });
            }
            if !ids.insert(id) {
                return Err(ConfigError::Validation {
                    field: "zones.id",
                    reason: format!("duplicate zone id `{id}`"),
                });
            }
            match zone.kind {
                ZoneKind::Portal => {
                    let has_path = zone
                        .portal_path
                        .as_deref()
                        .is_some_and(|p| !p.trim().is_empty());
                    if !has_path {
                        return Err(ConfigError::Validation {
                            field: "zones.portal_path",
                            reason: format!("portal zone `{id}` requires a non-empty portal_path"),
                        });
                    }
                    if zone.catch_all {
                        return Err(ConfigError::Validation {
                            field: "zones.catch_all",
                            reason: format!("portal zone `{id}` cannot be marked catch_all"),
                        });
                    }
                }
                ZoneKind::Desktop => {
                    if zone.catch_all {
                        catch_all_count += 1;
                    }
                }
            }
        }

        if catch_all_count > 1 {
            return Err(ConfigError::Validation {
                field: "zones.catch_all",
                reason: format!(
                    "expected at most 1 catch_all desktop zone, found {catch_all_count}"
                ),
            });
        }

        Ok(())
    }
}

const fn default_schema_version() -> u32 {
    CONFIG_SCHEMA_VERSION
}
