//! `protocol_version = 1` IPC message schemas (`command`, `preview_patch`,
//! `state_snapshot`, `event`) and wire envelope.

pub mod command;
pub mod envelope;
pub mod event;
pub mod preview;
pub mod snapshot;

pub use command::{IpcCommand, MAX_IPC_PATH_BYTES};
pub use envelope::{IPC_PROTOCOL_VERSION, IpcEnvelope, IpcMessage, IpcMessageKind};
pub use event::IpcEvent;
pub use preview::{FlavourPreviewOverrides, PreviewPatch};
pub use snapshot::{
    DockSummary, HotkeyConflict, InstalledFlavourSummary, InstalledWidgetSummary, LuauErrorCard,
    LuauErrorKind, ModuleStatus, StateSnapshot, WidgetRuntimeKind,
};
