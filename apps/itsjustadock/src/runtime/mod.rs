//! Core Runner runtime orchestration: lazy [`ModuleRuntime`] slots, 60 Hz
//! ephemeral `PreviewPatch`, [`CoreOrchestrator`], and MTA -> STA IPC bridge.

pub mod ipc_bridge;
pub mod module;
pub mod orchestrator;
pub mod preview;

#[cfg(windows)]
pub use ipc_bridge::IpcBridgeServer;
pub use ipc_bridge::RunnerWakeEvent;
pub use module::{
    GpuLifecycleState, ModuleError, ModuleFactory, ModuleInitContext, ModuleRuntime,
    Phase0ModuleFactory, Phase0ModuleHost, module_slot_index,
};
pub use orchestrator::{
    CoreOrchestrator, HOTKEY_ID_OPEN_SETTINGS, HOTKEY_ID_QUICK_HIDE_ZONES, HOTKEY_ID_TOGGLE_DOCK,
    HostSideEffect, HotkeyAction,
};
pub use preview::{PreviewState, convert_preview_overrides};
