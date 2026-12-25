//! Local never-synced runtime recovery state (`runtime_state.toml`,
//! `TECHNICAL_DESIGN.md` Section 5.2 & `BUILD_PLAN.md` `P2-01`).

use std::path::PathBuf;

use ijad_core::TopologyFingerprint;
use serde::{Deserialize, Serialize};

use crate::error::{ConfigError, ConfigResult};
use crate::schema::common::{CONFIG_SCHEMA_VERSION, RUNTIME_STATE_FILE_NAME};

/// Machine-local runtime state persisted outside the sync root
/// (`%LOCALAPPDATA%\ItsJustADock\runtime_state.toml` or `./data/runtime_state.toml`).
///
/// Tracks emergency recovery invariants such as whether `ItsJustADock` hid
/// Windows Explorer's native desktop icons (`WM_COMMAND 0x7402`) so crashes,
/// shutdowns, and uninstallers restore desktop icons deterministically.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RuntimeStateConfig {
    /// Configuration schema version (`1`).
    #[serde(default = "default_schema_version")]
    pub schema_version: u32,
    /// Set to `true` immediately before hiding `SysListView32` desktop icons;
    /// cleared only after restoration succeeds.
    #[serde(default)]
    pub explorer_icons_hidden_by_app: bool,
    /// Whether the 3-step First-Run Onboarding flow (`FR-CORE-02`) completed.
    #[serde(default)]
    pub onboarding_completed: bool,
    /// Most recently observed EDID topology fingerprint on this machine.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_active_topology: Option<TopologyFingerprint>,
}

impl Default for RuntimeStateConfig {
    fn default() -> Self {
        Self {
            schema_version: CONFIG_SCHEMA_VERSION,
            explorer_icons_hidden_by_app: false,
            onboarding_completed: false,
            last_active_topology: None,
        }
    }
}

impl RuntimeStateConfig {
    /// Validates `schema_version`.
    pub fn validate(&self) -> ConfigResult<()> {
        if self.schema_version != CONFIG_SCHEMA_VERSION {
            return Err(ConfigError::UnsupportedSchemaVersion {
                path: PathBuf::from(RUNTIME_STATE_FILE_NAME),
                found: self.schema_version,
                max_supported: CONFIG_SCHEMA_VERSION,
            });
        }
        Ok(())
    }
}

const fn default_schema_version() -> u32 {
    CONFIG_SCHEMA_VERSION
}
