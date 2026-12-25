//! Packaging-aware Windows 11 Auto-Start (`RESEARCH.md` Topic 40 & `BUILD_PLAN.md` P0-06).
//!
//! Automatically dispatches between:
//! - **Win32 Unpackaged (`HKCU\Software\Microsoft\Windows\CurrentVersion\Run`)**
//!   via `windows-registry 0.101` (per-user, zero UAC required).
//! - **MSIX Packaged (`Windows.ApplicationModel.StartupTask`)** via committed
//!   `windows-bindgen` WinRT bindings + `windows-future`.
//! - **Portable Mode (`portable.flag` beside executable)** — reports
//!   [`PackagingKind::Portable`] and refuses to mutate persistent OS startup
//!   state unless explicitly overridden.

use std::path::Path;

use crate::error::Win32Result;
use crate::wide::format_win32_command_line;

/// Default per-user Registry subkey for Win32 Auto-Start (no elevation required).
pub const DEFAULT_RUN_REGISTRY_SUBKEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";

/// Default Registry value name stored under `HKCU\...\Run`.
pub const DEFAULT_RUN_VALUE_NAME: &str = "ItsJustADock";

/// Default MSIX `StartupTask` `TaskId` declared in `AppxManifest.xml`.
pub const DEFAULT_MSIX_STARTUP_TASK_ID: &str = "ItsJustADockStartupTask";

/// Marker file placed beside `itsjustadock.exe` to activate Portable Mode
/// (`docs/TECHNICAL_DESIGN.md` Section 7.1).
pub const PORTABLE_FLAG_FILE: &str = "portable.flag";

/// Detected Windows distribution & runtime packaging mode.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PackagingKind {
    /// Standard per-user Win32 installation (Inno Setup or standalone binary).
    Win32Unpackaged,
    /// Microsoft Store or Sparse-Packaged MSIX identity.
    MsixPackaged {
        /// Package full name returned by `GetCurrentPackageFullName`.
        package_full_name: String,
    },
    /// Self-contained Portable Mode (`portable.flag` present beside executable).
    Portable,
}

impl PackagingKind {
    /// Returns `true` when running inside an MSIX package identity.
    #[must_use]
    pub const fn is_msix(&self) -> bool {
        matches!(self, Self::MsixPackaged { .. })
    }

    /// Returns `true` when running in Portable Mode (`portable.flag` detected).
    #[must_use]
    pub const fn is_portable(&self) -> bool {
        matches!(self, Self::Portable)
    }
}

/// Cross-platform representation of Windows 11 Auto-Start state across Win32
/// Registry and MSIX `StartupTask`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AutoStartState {
    /// Application is configured to start automatically at user logon.
    Enabled,
    /// Auto-start is currently disabled.
    Disabled,
    /// User explicitly disabled the MSIX startup task in Task Manager / Settings.
    DisabledByUser,
    /// Organization Group Policy / MDM prevents enabling auto-start.
    DisabledByPolicy,
    /// Organization Group Policy / MDM enforces auto-start.
    EnabledByPolicy,
    /// Auto-start is unavailable (for example, Portable Mode or non-Windows).
    Unsupported,
}

impl AutoStartState {
    /// Returns `true` when auto-start is effectively active at logon.
    #[must_use]
    pub const fn is_enabled(self) -> bool {
        matches!(self, Self::Enabled | Self::EnabledByPolicy)
    }
}

/// Pure-Rust packaging classification combining `portable.flag` presence with
/// the optional MSIX package full name from `GetCurrentPackageFullName`.
///
/// Priority:
/// 1. MSIX package identity takes precedence (Store/Sparse packages cannot be
///    portable).
/// 2. `portable.flag` beside the executable selects [`PackagingKind::Portable`].
/// 3. Otherwise [`PackagingKind::Win32Unpackaged`].
#[must_use]
pub fn classify_packaging(
    exe_dir: Option<&Path>,
    msix_package_full_name: Option<String>,
) -> PackagingKind {
    if let Some(name) = msix_package_full_name
        .map(|s| s.trim().to_owned())
        .filter(|s| !s.is_empty())
    {
        return PackagingKind::MsixPackaged {
            package_full_name: name,
        };
    }

    if let Some(dir) = exe_dir
        && dir.join(PORTABLE_FLAG_FILE).is_file()
    {
        return PackagingKind::Portable;
    }

    PackagingKind::Win32Unpackaged
}

/// Formats a Win32 `HKCU\...\Run` command line for `exe_path` and `args`.
pub fn build_run_command_line(exe_path: &Path, args: &[&str]) -> Win32Result<String> {
    let exe_str = exe_path.to_string_lossy();
    format_win32_command_line(&exe_str, args)
}

#[cfg(windows)]
mod win {
    use std::path::Path;

    use windows_registry::CURRENT_USER;

    use crate::bindings::{
        APPMODEL_ERROR_NO_PACKAGE, ERROR_FILE_NOT_FOUND, ERROR_INSUFFICIENT_BUFFER, ERROR_SUCCESS,
        GetCurrentPackageFullName,
    };
    use crate::error::{Win32Error, Win32Result};
    use crate::wide::from_wide_null_terminated;
    use crate::winrt_bindings::{StartupTask, StartupTaskState};

    use super::{
        AutoStartState, DEFAULT_MSIX_STARTUP_TASK_ID, DEFAULT_RUN_REGISTRY_SUBKEY,
        DEFAULT_RUN_VALUE_NAME, PackagingKind, build_run_command_line, classify_packaging,
    };

    /// Queries the current process's MSIX package full name via
    /// `GetCurrentPackageFullName`, returning `Ok(None)` for unpackaged Win32
    /// processes (`APPMODEL_ERROR_NO_PACKAGE`).
    pub fn current_package_full_name() -> Win32Result<Option<String>> {
        let mut len: u32 = 0;
        // SAFETY: First probe passes null buffer with length 0 as documented by
        // `GetCurrentPackageFullName`.
        let rc = unsafe { GetCurrentPackageFullName(&mut len, core::ptr::null_mut()) };
        if rc == APPMODEL_ERROR_NO_PACKAGE {
            return Ok(None);
        }
        if rc != ERROR_INSUFFICIENT_BUFFER {
            return Err(Win32Error::from_win32_code(
                "GetCurrentPackageFullName",
                rc as u32,
            ));
        }
        if len == 0 {
            return Ok(None);
        }

        let mut buf = vec![0u16; len as usize];
        // SAFETY: `buf` has capacity `len` UTF-16 code units matching the probed length.
        let rc2 = unsafe { GetCurrentPackageFullName(&mut len, buf.as_mut_ptr()) };
        if rc2 == APPMODEL_ERROR_NO_PACKAGE {
            return Ok(None);
        }
        if rc2 != ERROR_SUCCESS {
            return Err(Win32Error::from_win32_code(
                "GetCurrentPackageFullName",
                rc2 as u32,
            ));
        }
        let name = from_wide_null_terminated(&buf);
        if name.is_empty() {
            Ok(None)
        } else {
            Ok(Some(name))
        }
    }

    /// Detects the active packaging mode for the running process.
    pub fn detect_packaging() -> Win32Result<PackagingKind> {
        let pkg = current_package_full_name()?;
        let exe_dir = std::env::current_exe()
            .ok()
            .and_then(|p| p.parent().map(Path::to_path_buf));
        Ok(classify_packaging(exe_dir.as_deref(), pkg))
    }

    /// Per-user Win32 Registry Auto-Start manager backed by `windows-registry 0.101`
    /// (`HKCU\Software\Microsoft\Windows\CurrentVersion\Run`).
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct RegistryAutoStart {
        subkey: String,
        value_name: String,
    }

    impl Default for RegistryAutoStart {
        fn default() -> Self {
            Self::new()
        }
    }

    impl RegistryAutoStart {
        /// Creates a manager targeting the standard per-user Windows `Run` key.
        #[must_use]
        pub fn new() -> Self {
            Self {
                subkey: DEFAULT_RUN_REGISTRY_SUBKEY.to_owned(),
                value_name: DEFAULT_RUN_VALUE_NAME.to_owned(),
            }
        }

        /// Creates a manager targeting a custom `HKCU` subkey and value name
        /// (useful for isolated Windows CI integration tests).
        pub fn with_subkey(subkey: &str, value_name: &str) -> Win32Result<Self> {
            if subkey.trim().is_empty() {
                return Err(Win32Error::InvalidParameter {
                    name: "subkey",
                    reason: "registry subkey must not be empty".to_owned(),
                });
            }
            if value_name.trim().is_empty() {
                return Err(Win32Error::InvalidParameter {
                    name: "value_name",
                    reason: "registry value name must not be empty".to_owned(),
                });
            }
            Ok(Self {
                subkey: subkey.to_owned(),
                value_name: value_name.to_owned(),
            })
        }

        /// Returns the configured `HKCU` subkey path.
        #[must_use]
        pub fn subkey(&self) -> &str {
            &self.subkey
        }

        /// Returns the configured Registry value name.
        #[must_use]
        pub fn value_name(&self) -> &str {
            &self.value_name
        }

        /// Reads the currently registered command-line string, or `Ok(None)` if absent.
        pub fn read_command(&self) -> Win32Result<Option<String>> {
            let key = match CURRENT_USER.open(&self.subkey) {
                Ok(key) => key,
                Err(err) if is_not_found(&err) => return Ok(None),
                Err(err) => return Err(Win32Error::from_windows_error("RegOpenKeyExW", err)),
            };

            match key.get_string(&self.value_name) {
                Ok(val) => Ok(Some(val)),
                Err(err) if is_not_found(&err) => Ok(None),
                Err(err) => Err(Win32Error::from_windows_error("RegQueryValueExW", err)),
            }
        }

        /// Queries whether the Win32 Registry auto-start entry is currently present.
        pub fn state(&self) -> Win32Result<AutoStartState> {
            match self.read_command()? {
                Some(cmd) if !cmd.trim().is_empty() => Ok(AutoStartState::Enabled),
                _ => Ok(AutoStartState::Disabled),
            }
        }

        /// Writes a properly quoted command line into `HKCU\<subkey>\<value_name>`.
        pub fn enable(&self, exe_path: &Path, args: &[&str]) -> Win32Result<AutoStartState> {
            let command = build_run_command_line(exe_path, args)?;
            let key = CURRENT_USER
                .create(&self.subkey)
                .map_err(|err| Win32Error::from_windows_error("RegCreateKeyExW", err))?;
            key.set_string(&self.value_name, &command)
                .map_err(|err| Win32Error::from_windows_error("RegSetValueExW", err))?;
            Ok(AutoStartState::Enabled)
        }

        /// Removes `HKCU\<subkey>\<value_name>` cleanly (succeeds even if already absent).
        pub fn disable(&self) -> Win32Result<AutoStartState> {
            let key = match CURRENT_USER.options().read().write().open(&self.subkey) {
                Ok(key) => key,
                Err(err) if is_not_found(&err) => return Ok(AutoStartState::Disabled),
                Err(err) => return Err(Win32Error::from_windows_error("RegOpenKeyExW", err)),
            };

            match key.remove_value(&self.value_name) {
                Ok(()) => Ok(AutoStartState::Disabled),
                Err(err) if is_not_found(&err) => Ok(AutoStartState::Disabled),
                Err(err) => Err(Win32Error::from_windows_error("RegDeleteValueW", err)),
            }
        }
    }

    /// MSIX Store auto-start controller backed by WinRT
    /// `Windows.ApplicationModel.StartupTask`.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct MsixStartupTask {
        task_id: String,
    }

    impl Default for MsixStartupTask {
        fn default() -> Self {
            Self::new(DEFAULT_MSIX_STARTUP_TASK_ID)
        }
    }

    impl MsixStartupTask {
        /// Creates an MSIX startup task controller for `task_id`.
        #[must_use]
        pub fn new(task_id: impl Into<String>) -> Self {
            Self {
                task_id: task_id.into(),
            }
        }

        /// Queries the current MSIX `StartupTask` state.
        pub fn state(&self) -> Win32Result<AutoStartState> {
            let task = self.load_task()?;
            let raw_state = task
                .State()
                .map_err(|err| Win32Error::from_windows_error("StartupTask::State", err))?;
            Ok(map_startup_task_state(raw_state))
        }

        /// Requests Windows to enable the MSIX `StartupTask`.
        pub fn enable(&self) -> Win32Result<AutoStartState> {
            let task = self.load_task()?;
            let async_op = task.RequestEnableAsync().map_err(|err| {
                Win32Error::from_windows_error("StartupTask::RequestEnableAsync", err)
            })?;
            let raw_state = async_op.join().map_err(|err| {
                Win32Error::from_windows_error("StartupTask::RequestEnableAsync::join", err)
            })?;
            Ok(map_startup_task_state(raw_state))
        }

        /// Disables the MSIX `StartupTask`.
        pub fn disable(&self) -> Win32Result<AutoStartState> {
            let task = self.load_task()?;
            task.Disable()
                .map_err(|err| Win32Error::from_windows_error("StartupTask::Disable", err))?;
            self.state()
        }

        fn load_task(&self) -> Win32Result<StartupTask> {
            let async_op = StartupTask::GetAsync(&self.task_id)
                .map_err(|err| Win32Error::from_windows_error("StartupTask::GetAsync", err))?;
            async_op
                .join()
                .map_err(|err| Win32Error::from_windows_error("StartupTask::GetAsync::join", err))
        }
    }

    /// Unified packaging-aware Windows 11 Auto-Start facade.
    #[derive(Debug, Clone)]
    pub struct AutoStartManager {
        packaging: PackagingKind,
        registry: RegistryAutoStart,
        msix: MsixStartupTask,
    }

    impl AutoStartManager {
        /// Detects the active packaging mode and initializes the matching backend.
        pub fn detect() -> Win32Result<Self> {
            let packaging = detect_packaging()?;
            Ok(Self {
                packaging,
                registry: RegistryAutoStart::new(),
                msix: MsixStartupTask::default(),
            })
        }

        /// Returns the detected [`PackagingKind`].
        #[must_use]
        pub const fn packaging(&self) -> &PackagingKind {
            &self.packaging
        }

        /// Queries the current auto-start status.
        pub fn state(&self) -> Win32Result<AutoStartState> {
            match &self.packaging {
                PackagingKind::Win32Unpackaged => self.registry.state(),
                PackagingKind::MsixPackaged { .. } => self.msix.state(),
                PackagingKind::Portable => Ok(AutoStartState::Unsupported),
            }
        }

        /// Enables auto-start using the backend matching the active packaging mode.
        pub fn enable(&self, exe_path: &Path, args: &[&str]) -> Win32Result<AutoStartState> {
            match &self.packaging {
                PackagingKind::Win32Unpackaged => self.registry.enable(exe_path, args),
                PackagingKind::MsixPackaged { .. } => self.msix.enable(),
                PackagingKind::Portable => Err(Win32Error::AutoStartUnsupported {
                    reason:
                        "auto-start registry writes are disabled in Portable Mode (`portable.flag`)"
                            .to_owned(),
                }),
            }
        }

        /// Disables auto-start using the backend matching the active packaging mode.
        pub fn disable(&self) -> Win32Result<AutoStartState> {
            match &self.packaging {
                PackagingKind::Win32Unpackaged => self.registry.disable(),
                PackagingKind::MsixPackaged { .. } => self.msix.disable(),
                PackagingKind::Portable => Ok(AutoStartState::Unsupported),
            }
        }
    }

    fn is_not_found(err: &windows_result::Error) -> bool {
        err.code() == windows_result::WIN32_ERROR(ERROR_FILE_NOT_FOUND as u32).to_hresult()
    }

    const fn map_startup_task_state(state: StartupTaskState) -> AutoStartState {
        match state {
            StartupTaskState::Enabled => AutoStartState::Enabled,
            StartupTaskState::Disabled => AutoStartState::Disabled,
            StartupTaskState::DisabledByUser => AutoStartState::DisabledByUser,
            StartupTaskState::DisabledByPolicy => AutoStartState::DisabledByPolicy,
            StartupTaskState::EnabledByPolicy => AutoStartState::EnabledByPolicy,
            _ => AutoStartState::Unsupported,
        }
    }
}

#[cfg(windows)]
pub use win::{
    AutoStartManager, MsixStartupTask, RegistryAutoStart, current_package_full_name,
    detect_packaging,
};
