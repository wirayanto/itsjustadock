//! OS directory resolution, Portable Mode awareness, and Store build feature
//! flags for the Core Runner (`TECHNICAL_DESIGN.md` §7.1 & `AGENTS.md` §4 #11).

use std::path::{Path, PathBuf};

use ijad_config::{ConfigPaths, ConfigResult, ConfigStore, MachineId, StorageMode};

/// Log directory leaf under `%LOCALAPPDATA%\ItsJustADock\` or portable `./data/`.
pub const LOGS_DIR_NAME: &str = "logs";

/// Sibling Settings UI executable filename (`apps/itsjustadock-settings`).
#[cfg(windows)]
pub const SETTINGS_EXE_NAME: &str = "itsjustadock-settings.exe";
/// Sibling Settings UI executable filename on non-Windows hosts.
#[cfg(not(windows))]
pub const SETTINGS_EXE_NAME: &str = "itsjustadock-settings";

/// Indicates whether non-Store manual update checks are compiled into this
/// binary. Microsoft Store MSIX builds (`--features store-build`) strictly
/// compile out all update-check paths (`AGENTS.md` Section 4 #11).
pub const UPDATE_CHECK_COMPILED_IN: bool = !cfg!(feature = "store-build");

/// Resolved host directories for the Core Runner session.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RunnerDirectories {
    /// Directory containing `itsjustadock.exe`.
    pub exe_dir: PathBuf,
    /// Per-user non-roaming local directory (`%LOCALAPPDATA%` on Windows).
    pub local_app_data: PathBuf,
    /// Per-user roaming config directory (`%APPDATA%` on Windows).
    pub roaming_app_data: PathBuf,
    /// Resolved path to the sibling `itsjustadock-settings.exe` binary.
    pub settings_exe: PathBuf,
}

impl RunnerDirectories {
    /// Detects OS standard base directories from the current executable path
    /// and standard user profile environment variables.
    #[must_use]
    pub fn detect() -> Self {
        let exe_dir = std::env::current_exe()
            .ok()
            .and_then(|p| p.parent().map(Path::to_path_buf))
            .or_else(|| std::env::current_dir().ok())
            .unwrap_or_else(|| PathBuf::from("."));

        let local_app_data = std::env::var_os("LOCALAPPDATA")
            .filter(|v| !v.is_empty())
            .map(PathBuf::from)
            .or_else(|| {
                std::env::var_os("XDG_STATE_HOME")
                    .filter(|v| !v.is_empty())
                    .map(PathBuf::from)
            })
            .or_else(|| {
                std::env::var_os("HOME")
                    .filter(|v| !v.is_empty())
                    .map(|h| PathBuf::from(h).join(".local").join("share"))
            })
            .unwrap_or_else(|| exe_dir.join("local"));

        let roaming_app_data = std::env::var_os("APPDATA")
            .filter(|v| !v.is_empty())
            .map(PathBuf::from)
            .or_else(|| {
                std::env::var_os("XDG_CONFIG_HOME")
                    .filter(|v| !v.is_empty())
                    .map(PathBuf::from)
            })
            .or_else(|| {
                std::env::var_os("HOME")
                    .filter(|v| !v.is_empty())
                    .map(|h| PathBuf::from(h).join(".config"))
            })
            .unwrap_or_else(|| exe_dir.join("config"));

        let settings_exe = exe_dir.join(SETTINGS_EXE_NAME);

        Self {
            exe_dir,
            local_app_data,
            roaming_app_data,
            settings_exe,
        }
    }

    /// Opens a [`ConfigStore`] either from an explicit `--config-dir` override
    /// or from the resolved standard/Portable OS directories.
    pub fn open_config_store(
        &self,
        config_dir_override: Option<&Path>,
    ) -> ConfigResult<ConfigStore> {
        if let Some(root) = config_dir_override {
            let machine_id = default_machine_id();
            let paths = ConfigPaths::from_root_dir(root, machine_id);
            let mut store = ConfigStore::with_paths(paths);
            store.load_all_existing()?;
            return Ok(store);
        }

        ConfigStore::open_from_dirs(&self.exe_dir, &self.local_app_data, &self.roaming_app_data)
    }
}

/// Returns the local rolling logs directory (`<local_dir>/logs`, never synced).
#[must_use]
pub fn logs_dir_for(paths: &ConfigPaths) -> PathBuf {
    paths.local_dir.join(LOGS_DIR_NAME)
}

/// Returns `true` when running in Portable Mode (`portable.flag` beside executable).
#[must_use]
pub const fn is_portable(paths: &ConfigPaths) -> bool {
    matches!(paths.mode, StorageMode::Portable)
}

/// Derives a deterministic default [`MachineId`] from the machine hostname.
#[must_use]
pub fn default_machine_id() -> MachineId {
    let host = std::env::var("COMPUTERNAME")
        .or_else(|_| std::env::var("HOSTNAME"))
        .unwrap_or_else(|_| "workstation".to_owned());
    let user = std::env::var("USERNAME")
        .or_else(|_| std::env::var("USER"))
        .unwrap_or_else(|_| "user".to_owned());
    MachineId::generate(&host, &user)
}
