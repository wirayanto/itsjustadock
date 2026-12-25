//! Local bootstrap configuration (`bootstrap.toml`), Portable Mode detection
//! (`portable.flag`), and Portable Sync vs Machine-Local path resolution
//! (`TECHNICAL_DESIGN.md` Section 7.1).

use std::fmt;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::error::{ConfigError, ConfigResult};
use crate::schema::common::{
    APP_CONFIG_FILE_NAME, APP_DIR_NAME, BOOTSTRAP_FILE_NAME, CONFIG_SCHEMA_VERSION, ConfigFileKind,
    DOCKS_CONFIG_FILE_NAME, FLAVOURS_DIR_NAME, MACHINES_DIR_NAME, PORTABLE_DATA_DIR,
    PORTABLE_FLAG_FILE, RUNTIME_STATE_FILE_NAME, THEME_CONFIG_FILE_NAME, WIDGETS_CONFIG_FILE_NAME,
    WIDGETS_DIR_NAME, ZONES_RULES_FILE_NAME,
};

/// Validated friendly machine slug (`[a-z0-9][a-z0-9_-]{0,63}`) used to key
/// `<sync_root>/machines/<machine_id>.toml`.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct MachineId(String);

impl MachineId {
    /// Maximum allowed length of a [`MachineId`] slug.
    pub const MAX_LEN: usize = 64;

    /// Creates a validated `MachineId` (`[a-z0-9][a-z0-9_-]{0,63}`).
    pub fn new(raw: impl AsRef<str>) -> ConfigResult<Self> {
        let slug = raw.as_ref().trim().to_ascii_lowercase();
        if slug.is_empty() || slug.len() > Self::MAX_LEN {
            return Err(ConfigError::Validation {
                field: "machine_id",
                reason: format!("machine_id must be 1..={} ASCII slug chars", Self::MAX_LEN),
            });
        }
        let mut chars = slug.chars();
        let first_ok = chars
            .next()
            .is_some_and(|c| c.is_ascii_lowercase() || c.is_ascii_digit());
        let rest_ok =
            chars.all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-' || c == '_');
        if !first_ok || !rest_ok {
            return Err(ConfigError::Validation {
                field: "machine_id",
                reason: format!("invalid machine_id slug `{slug}`"),
            });
        }
        Ok(Self(slug))
    }

    /// Deterministically derives a clean, friendly `MachineId` (e.g.,
    /// `"pc-workstation-a7f3"`) from a raw hostname and disambiguating seed.
    #[must_use]
    pub fn generate(hostname: &str, seed: &str) -> Self {
        let mut prefix = String::new();
        let mut last_dash = false;
        for ch in hostname.trim().chars() {
            let lower = ch.to_ascii_lowercase();
            if lower.is_ascii_lowercase() || lower.is_ascii_digit() {
                prefix.push(lower);
                last_dash = false;
            } else if !prefix.is_empty() && !last_dash {
                prefix.push('-');
                last_dash = true;
            }
            if prefix.len() >= 40 {
                break;
            }
        }
        while prefix.ends_with('-') {
            prefix.pop();
        }
        if prefix.is_empty() {
            prefix.push_str("pc");
        }

        let mut hasher = blake3::Hasher::new();
        hasher.update(b"ijad:machine_id:v1:");
        hasher.update(hostname.as_bytes());
        hasher.update(&[0u8]);
        hasher.update(seed.as_bytes());
        let hex = hasher.finalize().to_hex();
        let suffix = &hex.as_str()[..4];

        Self(format!("{prefix}-{suffix}"))
    }

    /// Returns the normalized slug string.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl Default for MachineId {
    fn default() -> Self {
        Self("pc-default-0000".to_owned())
    }
}

impl fmt::Display for MachineId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

/// Active installation storage mode.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum StorageMode {
    /// Standard per-user installation (`%LOCALAPPDATA%` + `%APPDATA%` or `sync_root`).
    Standard,
    /// Self-contained Portable Mode (`portable.flag` beside executable → `./data/`).
    Portable,
}

/// Never-synced local bootstrap file (`%LOCALAPPDATA%\ItsJustADock\bootstrap.toml`
/// or `./data/bootstrap.toml` in Portable Mode).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BootstrapConfig {
    /// Configuration schema version (`1`).
    #[serde(default = "default_schema_version")]
    pub schema_version: u32,
    /// Friendly editable machine slug identifying `machines/<machine_id>.toml`.
    #[serde(default)]
    pub machine_id: MachineId,
    /// Optional path to a cloud-synced folder (OneDrive, Google Drive, Dropbox,
    /// Syncthing) or Git dotfiles repository. When `None`, defaults to the
    /// standard roaming config directory (or `./data/config` in Portable Mode).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sync_root: Option<PathBuf>,
}

impl Default for BootstrapConfig {
    fn default() -> Self {
        Self {
            schema_version: CONFIG_SCHEMA_VERSION,
            machine_id: MachineId::default(),
            sync_root: None,
        }
    }
}

impl BootstrapConfig {
    /// Validates `schema_version`, `machine_id`, and `sync_root`.
    pub fn validate(&self) -> ConfigResult<()> {
        if self.schema_version != CONFIG_SCHEMA_VERSION {
            return Err(ConfigError::UnsupportedSchemaVersion {
                path: PathBuf::from(BOOTSTRAP_FILE_NAME),
                found: self.schema_version,
                max_supported: CONFIG_SCHEMA_VERSION,
            });
        }
        let _ = MachineId::new(self.machine_id.as_str())?;
        if let Some(root) = &self.sync_root
            && root.as_os_str().is_empty()
        {
            return Err(ConfigError::Validation {
                field: "sync_root",
                reason: "sync_root must not be an empty path".to_owned(),
            });
        }
        Ok(())
    }
}

/// Fully resolved filesystem paths for both local-only and portable-synced
/// configuration artifacts.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConfigPaths {
    /// Whether Portable Mode (`portable.flag`) is active.
    pub mode: StorageMode,
    /// Never-synced local directory (`bootstrap.toml`, `runtime_state.toml`).
    pub local_dir: PathBuf,
    /// Path to `bootstrap.toml`.
    pub bootstrap_file: PathBuf,
    /// Path to `runtime_state.toml`.
    pub runtime_state_file: PathBuf,
    /// Active portable sync root (`app.toml`, `theme.toml`, `docks.toml`, etc.).
    pub sync_root: PathBuf,
    /// Directory containing machine-local EDID layout files (`<sync_root>/machines`).
    pub machines_dir: PathBuf,
    /// Active machine's layout file (`<sync_root>/machines/<machine_id>.toml`).
    pub machine_layout_file: PathBuf,
    /// Directory containing user-imported `.ijadflavour` packs.
    pub flavours_dir: PathBuf,
    /// Directory containing user-installed Luau widgets.
    pub widgets_dir: PathBuf,
}

impl ConfigPaths {
    /// Returns `true` when `portable.flag` exists as a regular file inside `exe_dir`.
    #[must_use]
    pub fn is_portable_exe_dir(exe_dir: &Path) -> bool {
        exe_dir.join(PORTABLE_FLAG_FILE).is_file()
    }

    /// Resolves where `bootstrap.toml` lives before it is loaded.
    #[must_use]
    pub fn resolve_bootstrap_location(
        exe_dir: &Path,
        local_app_data: &Path,
    ) -> (StorageMode, PathBuf) {
        if Self::is_portable_exe_dir(exe_dir) {
            let local_dir = exe_dir.join(PORTABLE_DATA_DIR);
            (StorageMode::Portable, local_dir)
        } else {
            let local_dir = local_app_data.join(APP_DIR_NAME);
            (StorageMode::Standard, local_dir)
        }
    }

    /// Resolves all configuration paths from explicit base directories and a
    /// loaded [`BootstrapConfig`].
    ///
    /// Passing explicit base directories keeps resolution 100% deterministic and
    /// testable on both Linux and Windows without mutating process environment
    /// variables.
    #[must_use]
    pub fn resolve(
        exe_dir: &Path,
        local_app_data: &Path,
        roaming_app_data: &Path,
        bootstrap: &BootstrapConfig,
    ) -> Self {
        let (mode, local_dir) = Self::resolve_bootstrap_location(exe_dir, local_app_data);
        let default_sync_root = match mode {
            StorageMode::Portable => local_dir.join("config"),
            StorageMode::Standard => roaming_app_data.join(APP_DIR_NAME).join("config"),
        };
        let sync_root = match &bootstrap.sync_root {
            Some(custom) if !custom.as_os_str().is_empty() => {
                if custom.is_relative() {
                    local_dir.join(custom)
                } else {
                    custom.clone()
                }
            }
            _ => default_sync_root,
        };

        let machines_dir = sync_root.join(MACHINES_DIR_NAME);
        let machine_layout_file = machines_dir.join(format!("{}.toml", bootstrap.machine_id));

        Self {
            mode,
            bootstrap_file: local_dir.join(BOOTSTRAP_FILE_NAME),
            runtime_state_file: local_dir.join(RUNTIME_STATE_FILE_NAME),
            flavours_dir: sync_root.join(FLAVOURS_DIR_NAME),
            widgets_dir: sync_root.join(WIDGETS_DIR_NAME),
            local_dir,
            sync_root,
            machines_dir,
            machine_layout_file,
        }
    }

    /// Convenience constructor for self-contained testing or direct single-root
    /// setups where local and portable directories share a known base.
    #[must_use]
    pub fn from_root_dir(root_dir: &Path, machine_id: MachineId) -> Self {
        let bootstrap = BootstrapConfig {
            schema_version: CONFIG_SCHEMA_VERSION,
            machine_id,
            sync_root: Some(root_dir.join("config")),
        };
        let local_dir = root_dir.join("local");
        let sync_root = root_dir.join("config");
        let machines_dir = sync_root.join(MACHINES_DIR_NAME);
        let machine_layout_file = machines_dir.join(format!("{}.toml", bootstrap.machine_id));
        Self {
            mode: StorageMode::Standard,
            bootstrap_file: local_dir.join(BOOTSTRAP_FILE_NAME),
            runtime_state_file: local_dir.join(RUNTIME_STATE_FILE_NAME),
            flavours_dir: sync_root.join(FLAVOURS_DIR_NAME),
            widgets_dir: sync_root.join(WIDGETS_DIR_NAME),
            local_dir,
            sync_root,
            machines_dir,
            machine_layout_file,
        }
    }

    /// Returns the exact file path for a given [`ConfigFileKind`].
    #[must_use]
    pub fn path_for(&self, kind: ConfigFileKind) -> PathBuf {
        match kind {
            ConfigFileKind::Bootstrap => self.bootstrap_file.clone(),
            ConfigFileKind::RuntimeState => self.runtime_state_file.clone(),
            ConfigFileKind::App => self.sync_root.join(APP_CONFIG_FILE_NAME),
            ConfigFileKind::Theme => self.sync_root.join(THEME_CONFIG_FILE_NAME),
            ConfigFileKind::Docks => self.sync_root.join(DOCKS_CONFIG_FILE_NAME),
            ConfigFileKind::ZonesRules => self.sync_root.join(ZONES_RULES_FILE_NAME),
            ConfigFileKind::Widgets => self.sync_root.join(WIDGETS_CONFIG_FILE_NAME),
            ConfigFileKind::MachineLayout => self.machine_layout_file.clone(),
        }
    }

    /// Classifies an arbitrary filesystem path into its corresponding
    /// [`ConfigFileKind`], if it matches one of the active configuration files.
    #[must_use]
    pub fn classify_path(&self, candidate: &Path) -> Option<ConfigFileKind> {
        let normalized_candidate = normalize_for_compare(candidate);
        ConfigFileKind::ALL
            .into_iter()
            .find(|&kind| normalize_for_compare(&self.path_for(kind)) == normalized_candidate)
    }
}

/// Normalizes a path for deterministic hash-map keying and equality checks
/// without requiring the file to exist on disk.
#[must_use]
pub(crate) fn normalize_for_compare(path: &Path) -> PathBuf {
    let resolved = std::fs::canonicalize(path).unwrap_or_else(|_| {
        if let (Some(parent), Some(name)) = (path.parent(), path.file_name()) {
            std::fs::canonicalize(parent)
                .map(|p| p.join(name))
                .unwrap_or_else(|_| path.to_path_buf())
        } else {
            path.to_path_buf()
        }
    });

    #[cfg(windows)]
    {
        // Windows filesystem paths are case-insensitive; lowercase for stable keys.
        let s = resolved.to_string_lossy();
        let stripped = s.strip_prefix(r"\\?\").unwrap_or(&s);
        PathBuf::from(stripped.to_ascii_lowercase())
    }
    #[cfg(not(windows))]
    {
        resolved
    }
}

const fn default_schema_version() -> u32 {
    CONFIG_SCHEMA_VERSION
}
