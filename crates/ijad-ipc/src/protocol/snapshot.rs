//! `kind = "state_snapshot"` runtime status payload sent from the Core Runner
//! to the isolated Settings UI (`docs/TECHNICAL_DESIGN.md` §8).

use ijad_core::{
    DockId, DockLayerMode, FlavourId, ModuleKind, MonitorInfo, MonitorKey, OsAppearanceState,
    ScreenEdge, TopologyFingerprint, WidgetId,
};
use serde::{Deserialize, Serialize};

use crate::error::{IpcError, IpcResult};

/// Full runtime status snapshot published by the Core Runner to Settings UI.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StateSnapshot {
    /// Semantic Core Runner version (e.g. `"0.1.0"`).
    pub core_version: String,
    /// Currently active global Multi-HIG Flavour identifier.
    pub active_flavour: FlavourId,
    /// Deterministic BLAKE3 fingerprint of currently attached physical monitors.
    pub topology_fingerprint: TopologyFingerprint,
    /// Connected physical monitors (`monitorDevicePath`, friendly names, bounds, DPI).
    #[serde(default)]
    pub monitors: Vec<MonitorInfo>,
    /// Runtime state and estimated memory footprint for each lazy feature module.
    #[serde(default)]
    pub modules: Vec<ModuleStatus>,
    /// Total Core Runner private working set memory in bytes.
    #[serde(default)]
    pub core_private_working_set_bytes: u64,
    /// Snapshot of reactive Windows 11 OS appearance, accessibility, and power flags.
    #[serde(default)]
    pub os_appearance: OsAppearanceState,
    /// Summary of configured/active Docks (used by Settings UI and multi-Dock ShellExt pickers).
    #[serde(default)]
    pub docks: Vec<DockSummary>,
    /// Global `RegisterHotKey` conflicts currently detected by the Core Runner.
    #[serde(default)]
    pub hotkey_conflicts: Vec<HotkeyConflict>,
    /// Built-in and user-imported `.ijadflavour` packs available on disk.
    #[serde(default)]
    pub installed_flavours: Vec<InstalledFlavourSummary>,
    /// Built-in and community Luau `.ijadwidget` entries known to the Core Runner.
    #[serde(default)]
    pub installed_widgets: Vec<InstalledWidgetSummary>,
    /// Active sandboxed Luau widget error boundary cards for Settings diagnostics.
    #[serde(default)]
    pub luau_errors: Vec<LuauErrorCard>,
    /// Whether the `--debug-overlay` diagnostic HUD is currently visible.
    #[serde(default)]
    pub debug_overlay_enabled: bool,
    /// Whether an uncommitted ephemeral [`PreviewPatch`](crate::protocol::preview::PreviewPatch)
    /// is currently active in Core Runner memory.
    #[serde(default)]
    pub preview_active: bool,
}

impl StateSnapshot {
    /// Validates semantic invariants on the snapshot fields.
    pub fn validate(&self) -> IpcResult<()> {
        if self.core_version.trim().is_empty() {
            return Err(IpcError::Validation {
                field: "payload.core_version",
                reason: "core_version must not be empty".to_owned(),
            });
        }
        FlavourId::new(self.active_flavour.as_str()).map_err(|err| IpcError::Validation {
            field: "payload.active_flavour",
            reason: err.to_string(),
        })?;
        for monitor in &self.monitors {
            if monitor.key.as_str().trim().is_empty() {
                return Err(IpcError::Validation {
                    field: "payload.monitors[].key",
                    reason: "monitor key must not be empty".to_owned(),
                });
            }
        }
        for flavour in &self.installed_flavours {
            FlavourId::new(flavour.id.as_str()).map_err(|err| IpcError::Validation {
                field: "payload.installed_flavours[].id",
                reason: err.to_string(),
            })?;
        }
        for dock in &self.docks {
            if dock.dock_id.0.trim().is_empty() {
                return Err(IpcError::Validation {
                    field: "payload.docks[].dock_id",
                    reason: "dock_id must not be empty".to_owned(),
                });
            }
        }
        for card in &self.luau_errors {
            card.validate()?;
        }
        Ok(())
    }
}

/// Live status and resource usage for an individual lazy-loaded feature module.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ModuleStatus {
    /// Feature module identifier (`dock`, `zones`, or `widgets`).
    pub module: ModuleKind,
    /// Configured enabled state (`app.toml [modules]`).
    pub enabled: bool,
    /// Whether the module's runtime HWNDs/workers are currently initialized.
    pub running: bool,
    /// Whether the module is temporarily paused by Hybrid Fullscreen Auto-Pause.
    #[serde(default)]
    pub paused_for_fullscreen: bool,
    /// Estimated RAM footprint attributable to this module, in bytes.
    #[serde(default)]
    pub estimated_ram_bytes: u64,
}

/// Compact summary of a Dock instance exposed to Settings UI and Shell Extension pickers.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DockSummary {
    /// Logical Dock identifier (`[[docks]].id`).
    pub dock_id: DockId,
    /// User-facing label (e.g., `"Primary Dock"`).
    pub label: String,
    /// Resolved physical monitor EDID key currently hosting this Dock, if active.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub monitor_key: Option<MonitorKey>,
    /// Active screen edge.
    pub edge: ScreenEdge,
    /// Active layering / auto-hide mode.
    pub layer: DockLayerMode,
}

/// Reported global `RegisterHotKey` registration conflict.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HotkeyConflict {
    /// Logical hotkey action identifier (e.g., `"toggle_dock"`, `"quick_hide_zones"`).
    pub action: String,
    /// Configured chord string (e.g., `"Win+Alt+D"`).
    pub binding: String,
    /// Diagnostic explanation (e.g., `"already registered by another application"`).
    pub reason: String,
}

/// Summary metadata for an installed built-in or user `.ijadflavour` pack.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct InstalledFlavourSummary {
    /// Validated flavour slug identifier.
    pub id: FlavourId,
    /// Human-readable display name.
    pub name: String,
    /// `true` for the 4 official built-in flavours (`Fluent`, `Glass`, `Adwaita`, `Breeze`).
    pub builtin: bool,
    /// Optional pack author string.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub author: Option<String>,
}

/// Execution runtime backing a Widget entry.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WidgetRuntimeKind {
    /// First-party Rust built-in widget.
    Builtin,
    /// Community sandboxed Luau (`mlua 0.12`) widget.
    Luau,
}

/// Summary metadata for an installed built-in or Luau widget.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct InstalledWidgetSummary {
    /// Unique widget identifier.
    pub id: WidgetId,
    /// Display name.
    pub name: String,
    /// Built-in Rust vs sandboxed Luau runtime.
    pub kind: WidgetRuntimeKind,
    /// Whether the widget is currently enabled.
    pub enabled: bool,
    /// Whether this widget requests opt-in Host-Mediated HTTPS network access.
    #[serde(default)]
    pub network_opt_in: bool,
}

/// Classification of a sandboxed Luau widget failure displayed on an inline error card.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LuauErrorKind {
    /// Luau script failed to compile / parse.
    Syntax,
    /// Uncaught runtime error inside Luau execution.
    Runtime,
    /// Exceeded the 5 ms `set_interrupt` watchdog budget (e.g., infinite loop).
    Timeout,
    /// Exceeded the 4–8 MB per-widget sandbox memory cap.
    MemoryLimit,
    /// Attempted a host API or domain outside declared `manifest.toml` permissions.
    PermissionDenied,
    /// Invalid or missing widget `manifest.toml`.
    ManifestInvalid,
}

/// Diagnostic error boundary card emitted when a Luau widget fails safely
/// without destabilizing healthy widgets or Core Runner modules.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LuauErrorCard {
    /// Faulting widget identifier.
    pub widget_id: WidgetId,
    /// Display name of the faulting widget.
    pub widget_name: String,
    /// Failure category.
    pub error_kind: LuauErrorKind,
    /// Optional 1-indexed Luau source line number.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub line: Option<u32>,
    /// Concise diagnostic message.
    pub message: String,
}

impl LuauErrorCard {
    /// Validates non-empty widget identifier and diagnostic message.
    pub fn validate(&self) -> IpcResult<()> {
        if self.widget_id.0.trim().is_empty() {
            return Err(IpcError::Validation {
                field: "luau_error.widget_id",
                reason: "widget_id must not be empty".to_owned(),
            });
        }
        if self.message.trim().is_empty() {
            return Err(IpcError::Validation {
                field: "luau_error.message",
                reason: "diagnostic message must not be empty".to_owned(),
            });
        }
        Ok(())
    }
}
