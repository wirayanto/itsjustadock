//! `kind = "event"` live push notifications and command acknowledgements sent
//! from the Core Runner to connected Settings UI, Shell Extension, or CLI peers
//! (`docs/TECHNICAL_DESIGN.md` §8).

use ijad_core::{FlavourId, ModuleKind, MonitorInfo, TopologyFingerprint};
use serde::{Deserialize, Serialize};

use crate::error::{IpcError, IpcResult};
use crate::protocol::snapshot::LuauErrorCard;

/// Asynchronous notification emitted by the Core Runner over IPC.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "event", rename_all = "snake_case")]
pub enum IpcEvent {
    /// Physical monitor topology or per-monitor DPI changed (`WM_DISPLAYCHANGE` / `QueryDisplayConfig`).
    MonitorsChanged {
        /// Newly computed BLAKE3 EDID topology fingerprint.
        topology_fingerprint: TopologyFingerprint,
        /// Updated list of connected physical monitors.
        monitors: Vec<MonitorInfo>,
    },

    /// A Multi-HIG Flavour swap (live preview or committed) completed.
    FlavourApplied {
        /// Identifier of the applied flavour.
        flavour_id: FlavourId,
        /// `true` if applied as an ephemeral `PreviewPatch`, `false` if committed.
        #[serde(default)]
        preview: bool,
        /// Measured live-swap duration in milliseconds, when instrumented.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        swap_duration_ms: Option<u32>,
    },

    /// Configuration syntax or validation failure encountered during hot-reload
    /// while preserving the last-known-good state.
    ConfigError {
        /// Filename or path of the offending configuration file (e.g., `"docks.toml"`).
        file: String,
        /// Optional 1-indexed line number from `toml_edit::Span`.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        line: Option<u32>,
        /// Optional 1-indexed column number from `toml_edit::Span`.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        column: Option<u32>,
        /// Human-readable error message.
        msg: String,
    },

    /// A configured global `RegisterHotKey` binding conflicted with Windows or another app.
    HotkeyConflict {
        /// Logical hotkey action identifier (e.g., `"toggle_dock"`).
        action: String,
        /// Conflicting chord string (e.g., `"Win+Alt+D"`).
        binding: String,
        /// Diagnostic reason for the conflict.
        reason: String,
    },

    /// A feature module changed enabled, running, or fullscreen-paused state.
    ModuleStateChanged {
        /// Affected feature module.
        module: ModuleKind,
        /// Configured enabled state.
        enabled: bool,
        /// Whether runtime resources are currently live.
        running: bool,
        /// Whether currently paused due to Hybrid Fullscreen Auto-Pause.
        #[serde(default)]
        paused_for_fullscreen: bool,
    },

    /// A sandboxed Luau widget entered its inline error boundary card.
    LuauWidgetError {
        /// Error diagnostic card details.
        card: LuauErrorCard,
    },

    /// An active ephemeral `PreviewPatch` was reverted (via `RevertPreview` or pipe disconnect).
    PreviewReverted {
        /// Short explanation of why the preview was reverted.
        reason: String,
    },

    /// Deterministic reply acknowledging execution of a peer [`IpcCommand`](crate::protocol::command::IpcCommand).
    CommandAck {
        /// Envelope `id` of the command being acknowledged.
        request_id: u64,
        /// `true` if the command succeeded; `false` otherwise.
        ok: bool,
        /// Optional error message when `ok == false`.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        error: Option<String>,
    },
}

impl IpcEvent {
    /// Validates semantic constraints on event fields.
    pub fn validate(&self) -> IpcResult<()> {
        match self {
            Self::MonitorsChanged { monitors, .. } => {
                for monitor in monitors {
                    if monitor.key.as_str().trim().is_empty() {
                        return Err(IpcError::Validation {
                            field: "payload.monitors[].key",
                            reason: "monitor key must not be empty".to_owned(),
                        });
                    }
                }
                Ok(())
            }
            Self::FlavourApplied { flavour_id, .. } => {
                FlavourId::new(flavour_id.as_str()).map_err(|err| IpcError::Validation {
                    field: "payload.flavour_id",
                    reason: err.to_string(),
                })?;
                Ok(())
            }
            Self::ConfigError { file, msg, .. } => {
                if file.trim().is_empty() {
                    return Err(IpcError::Validation {
                        field: "payload.file",
                        reason: "config error file must not be empty".to_owned(),
                    });
                }
                if msg.trim().is_empty() {
                    return Err(IpcError::Validation {
                        field: "payload.msg",
                        reason: "config error msg must not be empty".to_owned(),
                    });
                }
                Ok(())
            }
            Self::HotkeyConflict {
                action,
                binding,
                reason,
            } => {
                if action.trim().is_empty() || binding.trim().is_empty() || reason.trim().is_empty()
                {
                    return Err(IpcError::Validation {
                        field: "payload.hotkey_conflict",
                        reason: "action, binding, and reason must not be empty".to_owned(),
                    });
                }
                Ok(())
            }
            Self::LuauWidgetError { card } => card.validate(),
            Self::ModuleStateChanged { .. }
            | Self::PreviewReverted { .. }
            | Self::CommandAck { .. } => Ok(()),
        }
    }
}
