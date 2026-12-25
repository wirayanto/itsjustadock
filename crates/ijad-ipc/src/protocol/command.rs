//! `kind = "command"` messages sent from Settings UI, Shell Extension
//! (`ijad_shell_ext.dll`), or secondary CLI instances to the Core Runner.

use ijad_core::{DockId, FlavourId, ModuleKind};
use serde::{Deserialize, Serialize};

use crate::error::{IpcError, IpcResult};

/// Maximum UTF-8 byte length accepted for filesystem path arguments in IPC commands.
pub const MAX_IPC_PATH_BYTES: usize = 4096;

/// Control commands dispatched to the Core Runner over Named Pipe IPC.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "action", rename_all = "snake_case")]
pub enum IpcCommand {
    /// Lazily enables or tears down one of the 3 feature modules (`dock`, `zones`, `widgets`).
    SetModuleEnabled {
        /// Target feature module.
        module: ModuleKind,
        /// `true` to initialize and start the module; `false` to cleanly tear it down.
        enabled: bool,
    },

    /// Applies and persists a new active Multi-HIG Flavour (`< 100 ms` live swap).
    SetActiveFlavour {
        /// Validated flavour slug (`fluent`, `glass`, `adwaita`, `breeze`, or custom ID).
        #[serde(alias = "id")]
        flavour_id: FlavourId,
    },

    /// Pins a file, shortcut, executable, or folder to a Dock (typically from
    /// `ijad_shell_ext.dll` *"Pin to Dock"* or CLI).
    PinToDock {
        /// Target Dock ID (`None` targets the primary/default Dock).
        #[serde(default, skip_serializing_if = "Option::is_none")]
        dock_id: Option<DockId>,
        /// Absolute filesystem path or AUMID target to pin.
        path: String,
    },

    /// Creates a new Desktop Folder Portal backed by `path` (typically from
    /// `ijad_shell_ext.dll` *"Create Folder Portal"*).
    CreateFolderPortal {
        /// Directory path for the Folder Portal.
        path: String,
        /// Optional custom display title (defaults to directory basename when `None`).
        #[serde(default, skip_serializing_if = "Option::is_none")]
        title: Option<String>,
    },

    /// Toggles or sets Desktop Zones Quick-Hide visibility.
    QuickHideZones {
        /// `None` toggles current visibility; `Some(true)` hides, `Some(false)` shows.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        hidden: Option<bool>,
    },

    /// Forces an immediate reload of portable and machine-local TOML configuration.
    ReloadConfig,

    /// Focuses an already-open Settings UI window or launches `itsjustadock-settings.exe`.
    FocusSettings {
        /// Optional Settings navigation page identifier (e.g. `"appearance"`, `"docks"`).
        #[serde(default, skip_serializing_if = "Option::is_none")]
        page: Option<String>,
    },

    /// Requests an immediate [`StateSnapshot`](crate::protocol::snapshot::StateSnapshot)
    /// from the Core Runner (sent by Settings UI upon connect or manual refresh).
    RequestStateSnapshot,

    /// Explicitly reverts any active ephemeral [`PreviewPatch`](crate::protocol::preview::PreviewPatch)
    /// without disconnecting the Named Pipe session.
    RevertPreview,

    /// Toggles or sets the Core Runner `--debug-overlay` diagnostic HUD.
    ToggleDebugOverlay {
        /// `None` toggles current state; `Some(v)` sets explicitly.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        enabled: Option<bool>,
    },

    /// Signals a clean graceful exit (used by tray quit and Clean Uninstall hooks).
    Shutdown,
}

impl IpcCommand {
    /// Validates semantic constraints on command fields (non-empty paths, valid
    /// flavour slugs, zero interior NUL bytes).
    pub fn validate(&self) -> IpcResult<()> {
        match self {
            Self::SetModuleEnabled { .. }
            | Self::QuickHideZones { .. }
            | Self::ReloadConfig
            | Self::RequestStateSnapshot
            | Self::RevertPreview
            | Self::ToggleDebugOverlay { .. }
            | Self::Shutdown => Ok(()),
            Self::SetActiveFlavour { flavour_id } => {
                FlavourId::new(flavour_id.as_str()).map_err(|err| IpcError::Validation {
                    field: "payload.flavour_id",
                    reason: err.to_string(),
                })?;
                Ok(())
            }
            Self::PinToDock { dock_id, path } => {
                if let Some(id) = dock_id {
                    validate_non_empty_id("payload.dock_id", &id.0)?;
                }
                validate_path("payload.path", path)
            }
            Self::CreateFolderPortal { path, title } => {
                validate_path("payload.path", path)?;
                if let Some(t) = title {
                    validate_non_empty_no_nul("payload.title", t)?;
                }
                Ok(())
            }
            Self::FocusSettings { page } => {
                if let Some(p) = page {
                    validate_non_empty_no_nul("payload.page", p)?;
                }
                Ok(())
            }
        }
    }
}

fn validate_path(field: &'static str, path: &str) -> IpcResult<()> {
    let trimmed = path.trim();
    if trimmed.is_empty() {
        return Err(IpcError::Validation {
            field,
            reason: "path must not be empty".to_owned(),
        });
    }
    if path.len() > MAX_IPC_PATH_BYTES {
        return Err(IpcError::Validation {
            field,
            reason: format!(
                "path length ({} bytes) exceeds maximum ({MAX_IPC_PATH_BYTES} bytes)",
                path.len()
            ),
        });
    }
    if path.contains('\0') {
        return Err(IpcError::Validation {
            field,
            reason: "path must not contain NUL bytes".to_owned(),
        });
    }
    Ok(())
}

fn validate_non_empty_id(field: &'static str, value: &str) -> IpcResult<()> {
    validate_non_empty_no_nul(field, value)?;
    if value.len() > 128 {
        return Err(IpcError::Validation {
            field,
            reason: "identifier length must be <= 128 bytes".to_owned(),
        });
    }
    Ok(())
}

fn validate_non_empty_no_nul(field: &'static str, value: &str) -> IpcResult<()> {
    if value.trim().is_empty() {
        return Err(IpcError::Validation {
            field,
            reason: "value must not be empty".to_owned(),
        });
    }
    if value.contains('\0') {
        return Err(IpcError::Validation {
            field,
            reason: "value must not contain NUL bytes".to_owned(),
        });
    }
    Ok(())
}
