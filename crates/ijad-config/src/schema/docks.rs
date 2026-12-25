//! Portable logical Multi-Dock schema (`docks.toml`,
//! `TECHNICAL_DESIGN.md` Section 7.2 & `PRD.md` `FR-DOCK`).

use std::collections::HashSet;
use std::path::PathBuf;

use ijad_core::DockId;
use ijad_flavour::ThemeOverrides;
use serde::{Deserialize, Serialize};

use crate::error::{ConfigError, ConfigResult};
use crate::schema::common::{CONFIG_SCHEMA_VERSION, DOCKS_CONFIG_FILE_NAME};

/// Visual layout mode for a clickable Dock Folder Stack popup (`FR-DOCK-05`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FolderStackView {
    /// Icon grid popup.
    #[default]
    Grid,
    /// Compact vertical list popup.
    List,
}

/// Sort criterion for items displayed inside a Dock Folder Stack popup.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FolderStackSort {
    /// Alphabetical filename ordering.
    #[default]
    Name,
    /// Most-recently modified first.
    Modified,
    /// Grouped by file extension/type.
    Type,
    /// Ordered by file size.
    Size,
}

/// Individual pinned entry inside a Dock (`[[docks.items]]`).
///
/// Missing executables on another synced PC remain intact in `docks.toml` and
/// are flagged cleanly as broken-link badges at runtime (`FR-DOCK-05`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum DockItemConfig {
    /// Traditional Win32 executable (`.exe`).
    Executable {
        /// Filesystem path or known-folder token.
        path: String,
        /// Optional launch arguments.
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        args: Vec<String>,
        /// Optional custom display label.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        label: Option<String>,
        /// Optional custom icon path override.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        icon_override: Option<String>,
    },
    /// Shell shortcut (`.lnk`) resolved without shortcut arrow overlay by default.
    Shortcut {
        /// Path to the `.lnk` shortcut.
        path: String,
        /// Optional custom display label.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        label: Option<String>,
    },
    /// Microsoft Store / MSIX / UWP application activated via
    /// `IApplicationActivationManager` (`FR-DOCK-02`).
    Aumid {
        /// Application User Model ID (e.g., `"Microsoft.WindowsTerminal_8wekyb3d8bbwe!App"`).
        aumid: String,
        /// Optional custom display label.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        label: Option<String>,
    },
    /// Visual separator bar between item groups.
    Separator,
    /// Clickable frosted Folder Stack popup (`known:Downloads`, local folder, etc.).
    FolderStack {
        /// Folder path or portable token (`known:Downloads`, `known:Documents`, etc.).
        path: String,
        /// Grid vs list popup presentation.
        #[serde(default)]
        view: FolderStackView,
        /// Entry sort ordering.
        #[serde(default)]
        sort: FolderStackSort,
        /// Optional custom stack label.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        label: Option<String>,
    },
    /// Web bookmark opened in the user's default browser.
    Url {
        /// Target URL (`https://...`).
        url: String,
        /// Optional custom display label.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        label: Option<String>,
    },
}

/// Logical Dock definition (`[[docks]]` in `docks.toml`).
///
/// Hardware monitor bindings, edge, and layering live separately in
/// `machines/<machine_id>.toml` so syncing across PCs never overwrites monitor
/// placements.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DockDefinition {
    /// Stable logical Dock identifier (e.g., `"main-dock"`).
    pub id: DockId,
    /// Human-readable label displayed in Settings and File Explorer context menu.
    pub label: String,
    /// Whether this logical Dock is enabled.
    #[serde(default = "default_true")]
    pub enabled: bool,
    /// Optional source Dock ID whose items are mirrored live into this Dock.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mirror_from: Option<DockId>,
    /// Ordered pinned Dock items (ignored while `mirror_from` is `Some`).
    #[serde(default)]
    pub items: Vec<DockItemConfig>,
    /// Optional Layer-4 per-Dock Flavour overrides.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub theme_overrides: Option<ThemeOverrides>,
}

/// Portable Multi-Dock configuration (`<sync_root>/docks.toml`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DocksConfig {
    /// Configuration schema version (`1`).
    #[serde(default = "default_schema_version")]
    pub schema_version: u32,
    /// Logical Dock definitions (`[[docks]]`).
    #[serde(default)]
    pub docks: Vec<DockDefinition>,
}

impl Default for DocksConfig {
    fn default() -> Self {
        Self {
            schema_version: CONFIG_SCHEMA_VERSION,
            docks: vec![DockDefinition {
                id: DockId("main-dock".to_owned()),
                label: "Primary Dock".to_owned(),
                enabled: true,
                mirror_from: None,
                items: Vec::new(),
                theme_overrides: None,
            }],
        }
    }
}

impl DocksConfig {
    /// Validates `schema_version`, unique non-empty `DockId`s, and acyclic
    /// `mirror_from` references.
    pub fn validate(&self) -> ConfigResult<()> {
        if self.schema_version != CONFIG_SCHEMA_VERSION {
            return Err(ConfigError::UnsupportedSchemaVersion {
                path: PathBuf::from(DOCKS_CONFIG_FILE_NAME),
                found: self.schema_version,
                max_supported: CONFIG_SCHEMA_VERSION,
            });
        }

        let mut ids: HashSet<&str> = HashSet::with_capacity(self.docks.len());
        for dock in &self.docks {
            let id = dock.id.0.trim();
            if id.is_empty() {
                return Err(ConfigError::Validation {
                    field: "docks.id",
                    reason: "dock id must not be empty".to_owned(),
                });
            }
            if !ids.insert(id) {
                return Err(ConfigError::Validation {
                    field: "docks.id",
                    reason: format!("duplicate dock id `{id}`"),
                });
            }
            if let Some(mirror) = &dock.mirror_from
                && mirror.0.trim() == id
            {
                return Err(ConfigError::Validation {
                    field: "docks.mirror_from",
                    reason: format!("dock `{id}` cannot mirror itself"),
                });
            }
        }

        // Verify mirror targets exist and contain no cycles.
        for dock in &self.docks {
            let mut visited: HashSet<&str> = HashSet::new();
            visited.insert(dock.id.0.trim());
            let mut cursor = dock.mirror_from.as_ref().map(|m| m.0.trim());
            while let Some(target_id) = cursor {
                if !ids.contains(target_id) {
                    return Err(ConfigError::Validation {
                        field: "docks.mirror_from",
                        reason: format!("dock `{}` mirrors unknown dock `{target_id}`", dock.id.0),
                    });
                }
                if !visited.insert(target_id) {
                    return Err(ConfigError::Validation {
                        field: "docks.mirror_from",
                        reason: format!("cyclic mirror_from chain involving `{target_id}`"),
                    });
                }
                cursor = self
                    .docks
                    .iter()
                    .find(|d| d.id.0.trim() == target_id)
                    .and_then(|d| d.mirror_from.as_ref())
                    .map(|m| m.0.trim());
            }
        }

        Ok(())
    }
}

const fn default_schema_version() -> u32 {
    CONFIG_SCHEMA_VERSION
}

const fn default_true() -> bool {
    true
}
