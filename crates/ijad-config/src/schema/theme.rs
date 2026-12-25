//! Portable Layer-3 global Flavour overrides schema (`theme.toml`,
//! `TECHNICAL_DESIGN.md` Section 7.1 & `PRD.md` `FR-FLAVOURS-02`).

use std::path::PathBuf;

use ijad_flavour::ThemeOverrides;
use serde::{Deserialize, Serialize};

use crate::error::{ConfigError, ConfigResult};
use crate::schema::common::{CONFIG_SCHEMA_VERSION, THEME_CONFIG_FILE_NAME};

/// Portable global Layer-3 mix-and-match overrides (`<sync_root>/theme.toml`).
///
/// Wraps [`ijad_flavour::ThemeOverrides`] with a `schema_version` header so
/// user overrides (blur radius, squircle corner smoothing, specular rim, Breeze
/// auto de-float, fonts, accent source, etc.) persist cleanly and participate
/// in schema migrations.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ThemeConfig {
    /// Configuration schema version (`1`).
    #[serde(default = "default_schema_version")]
    pub schema_version: u32,
    /// Sparse Layer-3 overrides merged over the active Flavour + OS state.
    #[serde(flatten, default)]
    pub overrides: ThemeOverrides,
}

impl Default for ThemeConfig {
    fn default() -> Self {
        Self {
            schema_version: CONFIG_SCHEMA_VERSION,
            overrides: ThemeOverrides::default(),
        }
    }
}

impl ThemeConfig {
    /// Validates `schema_version` and optional override identifiers.
    pub fn validate(&self) -> ConfigResult<()> {
        if self.schema_version != CONFIG_SCHEMA_VERSION {
            return Err(ConfigError::UnsupportedSchemaVersion {
                path: PathBuf::from(THEME_CONFIG_FILE_NAME),
                found: self.schema_version,
                max_supported: CONFIG_SCHEMA_VERSION,
            });
        }
        if let Some(flavour_id) = &self.overrides.flavour_id {
            let _ = ijad_core::FlavourId::new(flavour_id.as_str()).map_err(|err| {
                ConfigError::Validation {
                    field: "flavour_id",
                    reason: err.to_string(),
                }
            })?;
        }
        Ok(())
    }
}

const fn default_schema_version() -> u32 {
    CONFIG_SCHEMA_VERSION
}
