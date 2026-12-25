//! Top-level `protocol_version = 1` IPC wire envelope (`docs/TECHNICAL_DESIGN.md` §8).
//!
//! Wire JSON shape:
//! ```json
//! {
//!   "protocol_version": 1,
//!   "id": 42,
//!   "kind": "preview_patch",
//!   "payload": {
//!     "target": "flavour",
//!     "active_flavour": "glass",
//!     "overrides": { "blur_radius": 24.0, "auto_defloat": true }
//!   }
//! }
//! ```

use serde::{Deserialize, Serialize};

use crate::error::{IpcError, IpcResult};
use crate::protocol::command::IpcCommand;
use crate::protocol::event::IpcEvent;
use crate::protocol::preview::PreviewPatch;
use crate::protocol::snapshot::StateSnapshot;

/// Wire protocol schema version supported by this crate (`protocol_version = 1`).
pub const IPC_PROTOCOL_VERSION: u32 = 1;

/// Lightweight discriminant identifying which of the 4 IPC message categories
/// an [`IpcEnvelope`] carries.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum IpcMessageKind {
    /// Control command (`Settings / ShellExt / CLI -> Core`).
    Command,
    /// Ephemeral 60 Hz live-preview patch (`Settings -> Core`).
    PreviewPatch,
    /// Full runtime status snapshot (`Core -> Settings`).
    StateSnapshot,
    /// Live push notification or command acknowledgement (`Core -> Settings / ShellExt / CLI`).
    Event,
}

/// Tagged IPC message body flattened onto [`IpcEnvelope`] as `"kind"` and `"payload"`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", content = "payload", rename_all = "snake_case")]
pub enum IpcMessage {
    /// Control command (`kind = "command"`).
    Command(IpcCommand),
    /// Ephemeral live-preview patch (`kind = "preview_patch"`).
    PreviewPatch(PreviewPatch),
    /// Full runtime state snapshot (`kind = "state_snapshot"`).
    StateSnapshot(Box<StateSnapshot>),
    /// Live notification or acknowledgement (`kind = "event"`).
    Event(IpcEvent),
}

impl IpcMessage {
    /// Returns the lightweight [`IpcMessageKind`] tag for this message.
    #[must_use]
    pub const fn kind(&self) -> IpcMessageKind {
        match self {
            Self::Command(_) => IpcMessageKind::Command,
            Self::PreviewPatch(_) => IpcMessageKind::PreviewPatch,
            Self::StateSnapshot(_) => IpcMessageKind::StateSnapshot,
            Self::Event(_) => IpcMessageKind::Event,
        }
    }

    /// Validates domain and safety invariants for the inner message payload.
    pub fn validate(&self) -> IpcResult<()> {
        match self {
            Self::Command(cmd) => cmd.validate(),
            Self::PreviewPatch(patch) => patch.validate(),
            Self::StateSnapshot(snapshot) => snapshot.validate(),
            Self::Event(event) => event.validate(),
        }
    }
}

/// Versioned top-level JSON IPC envelope carried inside every 4-byte length-prefixed frame.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct IpcEnvelope {
    /// Wire protocol version (`1`). Messages with any other version are rejected.
    pub protocol_version: u32,
    /// Caller-assigned correlation / sequence identifier echoed by `CommandAck`.
    pub id: u64,
    /// Message category (`kind`) and strongly-typed `payload`.
    #[serde(flatten)]
    pub message: IpcMessage,
}

impl IpcEnvelope {
    /// Creates a new `protocol_version = 1` envelope wrapping `message`.
    #[must_use]
    pub const fn new(id: u64, message: IpcMessage) -> Self {
        Self {
            protocol_version: IPC_PROTOCOL_VERSION,
            id,
            message,
        }
    }

    /// Convenience constructor for a `kind = "command"` envelope.
    #[must_use]
    pub const fn command(id: u64, command: IpcCommand) -> Self {
        Self::new(id, IpcMessage::Command(command))
    }

    /// Convenience constructor for a `kind = "preview_patch"` envelope.
    #[must_use]
    pub const fn preview_patch(id: u64, patch: PreviewPatch) -> Self {
        Self::new(id, IpcMessage::PreviewPatch(patch))
    }

    /// Convenience constructor for a `kind = "state_snapshot"` envelope.
    #[must_use]
    pub fn state_snapshot(id: u64, snapshot: StateSnapshot) -> Self {
        Self::new(id, IpcMessage::StateSnapshot(Box::new(snapshot)))
    }

    /// Convenience constructor for a `kind = "event"` envelope.
    #[must_use]
    pub const fn event(id: u64, event: IpcEvent) -> Self {
        Self::new(id, IpcMessage::Event(event))
    }

    /// Returns the [`IpcMessageKind`] of the enclosed message.
    #[must_use]
    pub const fn kind(&self) -> IpcMessageKind {
        self.message.kind()
    }

    /// Validates `protocol_version == 1` and all inner payload constraints.
    pub fn validate(&self) -> IpcResult<()> {
        if self.protocol_version != IPC_PROTOCOL_VERSION {
            return Err(IpcError::UnsupportedProtocolVersion {
                found: self.protocol_version,
                expected: IPC_PROTOCOL_VERSION,
            });
        }
        self.message.validate()
    }

    /// Validates and serializes this envelope into compact UTF-8 JSON bytes.
    pub fn to_json_bytes(&self) -> IpcResult<Vec<u8>> {
        self.validate()?;
        serde_json::to_vec(self).map_err(|err| IpcError::JsonSerialize {
            message: err.to_string(),
        })
    }

    /// Validates and serializes this envelope into a compact UTF-8 JSON string.
    pub fn to_json_string(&self) -> IpcResult<String> {
        self.validate()?;
        serde_json::to_string(self).map_err(|err| IpcError::JsonSerialize {
            message: err.to_string(),
        })
    }

    /// Parses and validates an [`IpcEnvelope`] from UTF-8 JSON bytes.
    ///
    /// Rejects non-UTF-8 payloads, malformed JSON, unsupported `protocol_version`
    /// values (including future protocol versions carrying unknown `kind` tags),
    /// and semantically invalid message payloads.
    pub fn from_json_slice(bytes: &[u8]) -> IpcResult<Self> {
        let text = std::str::from_utf8(bytes)?;
        Self::from_json_str(text)
    }

    /// Parses and validates an [`IpcEnvelope`] from a JSON string slice.
    pub fn from_json_str(text: &str) -> IpcResult<Self> {
        match serde_json::from_str::<Self>(text) {
            Ok(envelope) => {
                envelope.validate()?;
                Ok(envelope)
            }
            Err(parse_err) => {
                // If parsing failed because a peer sent a newer protocol version
                // containing an unrecognized `kind` or payload shape, surface the
                // deterministic `UnsupportedProtocolVersion` error instead of a
                // generic JSON schema failure.
                if let Ok(probe) = serde_json::from_str::<ProtocolVersionProbe>(text)
                    && let Some(found) = probe.protocol_version
                    && found != IPC_PROTOCOL_VERSION
                {
                    return Err(IpcError::UnsupportedProtocolVersion {
                        found,
                        expected: IPC_PROTOCOL_VERSION,
                    });
                }
                Err(IpcError::InvalidJson {
                    message: parse_err.to_string(),
                })
            }
        }
    }
}

#[derive(Deserialize)]
struct ProtocolVersionProbe {
    #[serde(default)]
    protocol_version: Option<u32>,
}
