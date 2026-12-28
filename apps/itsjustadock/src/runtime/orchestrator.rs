//! Core Runner pure-logic orchestrator (`CoreOrchestrator`, `P0-09`).
//!
//! Coordinates configuration persistence (`ConfigStore`), 5-layer Flavour
//! resolution (`Arc<ResolvedTheme>`), ephemeral 60 Hz `PreviewPatch` handling,
//! lazy `Option<Box<dyn ModuleRuntime>>` lifecycle (`FR-CORE-01`), Hybrid
//! Per-Monitor Fullscreen Auto-Pause (`FR-CORE-04`), EDID monitor topology,
//! localization (`en-US` / `id-ID`), System Tray actions, global hotkeys, and
//! `--debug-overlay` telemetry — 100% testable on Linux & Windows without a live
//! Win32 HWND.

use std::sync::Arc;
use std::time::Instant;

use fluent_bundle::FluentValue;
use ijad_config::{
    ConfigFileKind, ConfigStore, DockItemConfig, FullscreenPauseScope, ReloadOutcome, WatchEvent,
    ZoneDefinition, ZoneKind,
};
use ijad_core::{
    DockLayerMode, FlavourId, GenerationId, ModuleKind, OsAppearanceState, ScreenEdge, SystemClock,
    ZoneId,
};
use ijad_flavour::{
    FlavourRegistry, ResolvedTheme, ThemeOverrides, ThemeResolveInput, resolve_theme,
};
use ijad_gfx::GpuBackendKind;
use ijad_ipc::{
    DockSummary, HotkeyConflict, InstalledFlavourSummary, IpcCommand, IpcEnvelope, IpcEvent,
    IpcMessage, ModuleStatus, PreviewPatch, StateSnapshot,
};
use ijad_win32::{
    DisplayTopologySnapshot, FullscreenChanged, FullscreenEvaluationConfig, FullscreenReason,
    FullscreenTracker, HybridFullscreenReport, TrayMenuItem,
};
use tracing::{debug, info, warn};

use crate::i18n::{Localizer, SupportedLocale};
use crate::overlay::{DebugOverlayFrame, DebugOverlayMetrics, build_debug_overlay_frame};
use crate::runtime::module::{
    GpuLifecycleState, ModuleFactory, ModuleInitContext, ModuleRuntime, Phase0ModuleFactory,
    module_slot_index,
};
use crate::runtime::preview::PreviewState;
use crate::tray::{TrayAction, TrayMenuState, build_tray_menu, tray_tooltip};

/// Win32 `RegisterHotKey` ID for `hotkeys.toggle_dock`.
pub const HOTKEY_ID_TOGGLE_DOCK: i32 = 1;
/// Win32 `RegisterHotKey` ID for `hotkeys.quick_hide_zones`.
pub const HOTKEY_ID_QUICK_HIDE_ZONES: i32 = 2;
/// Win32 `RegisterHotKey` ID for `hotkeys.open_settings`.
pub const HOTKEY_ID_OPEN_SETTINGS: i32 = 3;

/// Logical global hotkey action triggered by `WM_HOTKEY`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum HotkeyAction {
    /// Toggle Dock visibility / enablement (`Win+Alt+D` default).
    ToggleDock,
    /// Toggle Desktop Zones Quick-Hide (`Win+Alt+Z` default).
    QuickHideZones,
    /// Launch or focus the isolated WinUI 3 Settings UI (`Win+Alt+Comma` default).
    OpenSettings,
}

impl HotkeyAction {
    /// Decodes a Win32 `WM_HOTKEY` integer ID into a [`HotkeyAction`].
    #[must_use]
    pub const fn from_id(id: i32) -> Option<Self> {
        match id {
            HOTKEY_ID_TOGGLE_DOCK => Some(Self::ToggleDock),
            HOTKEY_ID_QUICK_HIDE_ZONES => Some(Self::QuickHideZones),
            HOTKEY_ID_OPEN_SETTINGS => Some(Self::OpenSettings),
            _ => None,
        }
    }
}

/// Host-level side effect requested by [`CoreOrchestrator`] for execution on
/// the Win32 STA shell layer (keeps orchestrator 100% pure and testable).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HostSideEffect {
    /// Re-register global Win32 hotkeys from `app.toml [hotkeys]`.
    SyncHotkeys,
    /// Create, refresh, or destroy the lazy `--debug-overlay` HUD window.
    SyncDebugOverlay {
        /// Desired visibility state.
        enabled: bool,
    },
    /// Refresh the System Tray hover tooltip (e.g., locale or fullscreen change).
    UpdateTrayTooltip {
        /// Localized tooltip text.
        tooltip: String,
    },
    /// Open the active portable configuration directory in File Explorer.
    OpenConfigFolder,
    /// Open the local rolling logs directory in File Explorer.
    OpenLogsFolder,
    /// Launch or focus the isolated `itsjustadock-settings.exe` process.
    LaunchSettings {
        /// Optional Settings page slug (e.g., `"appearance"`, `"docks"`).
        page: Option<String>,
    },
    /// Begin graceful Core Runner shutdown.
    RequestShutdown,
}

/// Pure-logic Core Runner orchestrator owning config state, lazy module slots,
/// 5-layer Flavour resolution, Fullscreen Auto-Pause, and IPC dispatch.
pub struct CoreOrchestrator {
    store: ConfigStore,
    flavours: FlavourRegistry,
    os_appearance: OsAppearanceState,
    resolved_theme: Arc<ResolvedTheme>,
    preview: PreviewState,
    clock: SystemClock,
    topology: DisplayTopologySnapshot,
    fullscreen_tracker: FullscreenTracker,
    factory: Box<dyn ModuleFactory>,
    modules: [Option<Box<dyn ModuleRuntime>>; 3],
    gpu_lifecycle: GpuLifecycleState,
    l10n: Localizer,
    os_locale: Option<String>,
    cli_locale_override: Option<String>,
    hotkey_conflicts: Vec<HotkeyConflict>,
    zones_quick_hidden: bool,
    debug_overlay_enabled: bool,
    next_event_id: u64,
    outbound_events: Vec<IpcEvent>,
    side_effects: Vec<HostSideEffect>,
    last_diagnostic: Option<String>,
    shutdown_requested: bool,
}

impl CoreOrchestrator {
    /// Creates a new [`CoreOrchestrator`] using the default [`Phase0ModuleFactory`].
    #[must_use]
    pub fn new(
        store: ConfigStore,
        os_appearance: OsAppearanceState,
        topology: DisplayTopologySnapshot,
        os_locale: Option<String>,
        cli_locale_override: Option<String>,
        debug_overlay_enabled: bool,
    ) -> Self {
        Self::with_factory(
            store,
            os_appearance,
            topology,
            os_locale,
            cli_locale_override,
            debug_overlay_enabled,
            Box::new(Phase0ModuleFactory),
        )
    }

    /// Creates a [`CoreOrchestrator`] with an injectable [`ModuleFactory`]
    /// (used both for Phase 1–3 concrete modules and deterministic unit tests).
    #[must_use]
    pub fn with_factory(
        store: ConfigStore,
        os_appearance: OsAppearanceState,
        topology: DisplayTopologySnapshot,
        os_locale: Option<String>,
        cli_locale_override: Option<String>,
        debug_overlay_enabled: bool,
        factory: Box<dyn ModuleFactory>,
    ) -> Self {
        let flavours = FlavourRegistry::with_builtins();
        let configured_locale = cli_locale_override
            .as_deref()
            .unwrap_or(&store.snapshot().app.locale);
        let l10n = Localizer::from_config(configured_locale, os_locale.as_deref());
        let preview = PreviewState::new();
        let resolved_theme = compute_theme(&flavours, &store, &os_appearance, &preview);

        let mut orchestrator = Self {
            store,
            flavours,
            os_appearance,
            resolved_theme,
            preview,
            clock: SystemClock::new(),
            topology,
            fullscreen_tracker: FullscreenTracker::new(),
            factory,
            modules: [None, None, None],
            gpu_lifecycle: GpuLifecycleState::default(),
            l10n,
            os_locale,
            cli_locale_override,
            hotkey_conflicts: Vec::new(),
            zones_quick_hidden: false,
            debug_overlay_enabled,
            next_event_id: 1,
            outbound_events: Vec::new(),
            side_effects: Vec::new(),
            last_diagnostic: None,
            shutdown_requested: false,
        };

        orchestrator.sync_modules_with_config();
        if debug_overlay_enabled {
            orchestrator
                .side_effects
                .push(HostSideEffect::SyncDebugOverlay { enabled: true });
        }
        orchestrator
    }

    /// Returns a reference to the backing [`ConfigStore`].
    #[must_use]
    pub const fn store(&self) -> &ConfigStore {
        &self.store
    }

    /// Returns the currently active 5-layer [`Arc<ResolvedTheme>`].
    #[must_use]
    pub const fn resolved_theme(&self) -> &Arc<ResolvedTheme> {
        &self.resolved_theme
    }

    /// Returns the active [`Localizer`].
    #[must_use]
    pub const fn localizer(&self) -> &Localizer {
        &self.l10n
    }

    /// Returns the active physical monitor EDID [`DisplayTopologySnapshot`].
    #[must_use]
    pub const fn topology(&self) -> &DisplayTopologySnapshot {
        &self.topology
    }

    /// Returns the reactive [`OsAppearanceState`].
    #[must_use]
    pub const fn os_appearance(&self) -> &OsAppearanceState {
        &self.os_appearance
    }

    /// Returns the GPU residency tracker (`FR-CORE-01`).
    #[must_use]
    pub const fn gpu_lifecycle(&self) -> &GpuLifecycleState {
        &self.gpu_lifecycle
    }

    /// Returns `true` if `kind` currently has an instantiated running [`ModuleRuntime`].
    #[must_use]
    pub fn is_module_running(&self, kind: ModuleKind) -> bool {
        self.modules[module_slot_index(kind)].is_some()
    }

    /// Returns `true` if any active module currently has running animations.
    #[must_use]
    pub fn has_active_animations(&self) -> bool {
        self.modules
            .iter()
            .flatten()
            .any(|m| m.has_active_animations())
    }

    /// Returns `true` if `--debug-overlay` is currently enabled.
    #[must_use]
    pub const fn debug_overlay_enabled(&self) -> bool {
        self.debug_overlay_enabled
    }

    /// Returns `true` if an uncommitted ephemeral `PreviewPatch` is active.
    #[must_use]
    pub fn preview_active(&self) -> bool {
        self.preview.is_active()
    }

    /// Returns `true` if graceful shutdown has been requested.
    #[must_use]
    pub const fn shutdown_requested(&self) -> bool {
        self.shutdown_requested
    }

    /// Returns the most recently formatted localized diagnostic string, if any.
    #[must_use]
    pub fn last_diagnostic(&self) -> Option<&str> {
        self.last_diagnostic.as_deref()
    }

    /// Returns `true` if Fullscreen Auto-Pause is active on at least one monitor.
    #[must_use]
    pub fn is_fullscreen_paused(&self) -> bool {
        self.store.snapshot().app.fullscreen_pause.enabled
            && self.fullscreen_tracker.any_fullscreen()
    }

    /// Builds a [`FullscreenEvaluationConfig`] synchronized with `app.toml [fullscreen_pause]`.
    #[must_use]
    pub fn fullscreen_evaluation_config(&self) -> FullscreenEvaluationConfig {
        let mut cfg = FullscreenEvaluationConfig::for_current_process();
        for exe in &self.store.snapshot().app.fullscreen_pause.whitelist_exes {
            cfg = cfg.with_whitelisted_process(exe);
        }
        cfg
    }

    /// Drains all queued [`HostSideEffect`]s emitted since the last call.
    pub fn drain_side_effects(&mut self) -> Vec<HostSideEffect> {
        std::mem::take(&mut self.side_effects)
    }

    /// Drains all queued outbound [`IpcEvent`]s emitted since the last call.
    pub fn drain_outbound_events(&mut self) -> Vec<IpcEvent> {
        std::mem::take(&mut self.outbound_events)
    }

    /// Updates recorded global hotkey registration conflicts and emits
    /// localized diagnostic events.
    pub fn set_hotkey_conflicts(&mut self, conflicts: Vec<HotkeyConflict>) {
        self.hotkey_conflicts = conflicts;
        for conflict in &self.hotkey_conflicts {
            let formatted = self.l10n.format(
                "tray-diag-hotkey-conflict",
                &[
                    ("action", FluentValue::from(conflict.action.as_str())),
                    ("binding", FluentValue::from(conflict.binding.as_str())),
                ],
            );
            warn!(
                action = %conflict.action,
                binding = %conflict.binding,
                reason = %conflict.reason,
                "{formatted}"
            );
            self.last_diagnostic = Some(formatted);
            self.outbound_events.push(IpcEvent::HotkeyConflict {
                action: conflict.action.clone(),
                binding: conflict.binding.clone(),
                reason: conflict.reason.clone(),
            });
        }
    }

    /// Builds the localized System Tray popup menu (`en-US` / `id-ID`).
    #[must_use]
    pub fn build_tray_menu(&self) -> Vec<TrayMenuItem> {
        let modules = self.store.snapshot().app.modules;
        let state = TrayMenuState {
            dock_enabled: modules.dock,
            zones_enabled: modules.zones,
            widgets_enabled: modules.widgets,
            zones_quick_hidden: self.zones_quick_hidden,
            active_flavour: self.effective_flavour_id(),
            debug_overlay_enabled: self.debug_overlay_enabled,
        };
        build_tray_menu(&state, &self.l10n)
    }

    /// Returns the localized System Tray hover tooltip (`en-US` / `id-ID`).
    #[must_use]
    pub fn tray_tooltip(&self) -> String {
        tray_tooltip(self.is_fullscreen_paused(), &self.l10n)
    }

    /// Builds a complete [`DebugOverlayFrame`] for `--debug-overlay` rendering
    /// (also directly consumable by headless Direct2D WARP tests).
    #[must_use]
    pub fn build_debug_overlay_frame(
        &self,
        frame_time_ms: f32,
        fps: f32,
        gpu_generation: Option<GenerationId>,
        gpu_backend: Option<GpuBackendKind>,
        process_handle_count: u32,
        private_working_set_bytes: u64,
    ) -> DebugOverlayFrame {
        let metrics = DebugOverlayMetrics {
            frame_time_ms,
            fps,
            gpu_generation,
            gpu_backend,
            fullscreen_active: self.is_fullscreen_paused(),
            fullscreen_paused_monitors: self.fullscreen_tracker.active_monitors().count(),
            process_handle_count,
            private_working_set_bytes,
            active_flavour: self.effective_flavour_id(),
            monitor_count: self.topology.monitors.len(),
            topology_fingerprint: self.topology.fingerprint.clone(),
            modules: self.collect_module_statuses(),
        };
        build_debug_overlay_frame(&metrics, &self.resolved_theme, &self.l10n)
    }

    /// Builds a complete [`StateSnapshot`] for Settings UI & IPC inspection.
    #[must_use]
    pub fn build_state_snapshot(&self, core_private_working_set_bytes: u64) -> StateSnapshot {
        let snapshot = self.store.snapshot();
        let topo_layout = snapshot
            .machine_layout
            .topologies
            .get(&self.topology.fingerprint);

        let docks = snapshot
            .docks
            .docks
            .iter()
            .map(|dock| {
                let placement = topo_layout.and_then(|t| t.docks.get(&dock.id));
                let monitor_key = placement.and_then(|p| {
                    ijad_core::resolve_monitor(&p.monitor_target, &self.topology.monitors, None)
                        .map(|m| m.key.clone())
                });
                DockSummary {
                    dock_id: dock.id.clone(),
                    label: dock.label.clone(),
                    monitor_key,
                    edge: placement.map_or(ScreenEdge::Bottom, |p| p.edge),
                    layer: placement.map_or(DockLayerMode::Intellihide, |p| p.layer),
                }
            })
            .collect();

        let installed_flavours = self
            .flavours
            .iter()
            .map(|m| InstalledFlavourSummary {
                id: m.id.clone(),
                name: m.name.clone(),
                builtin: m.id.is_builtin(),
                author: if m.author.is_empty() {
                    None
                } else {
                    Some(m.author.clone())
                },
            })
            .collect();

        StateSnapshot {
            core_version: env!("CARGO_PKG_VERSION").to_owned(),
            active_flavour: self.effective_flavour_id(),
            topology_fingerprint: self.topology.fingerprint.clone(),
            monitors: self.topology.monitors.clone(),
            modules: self.collect_module_statuses(),
            core_private_working_set_bytes,
            os_appearance: self.os_appearance,
            docks,
            hotkey_conflicts: self.hotkey_conflicts.clone(),
            installed_flavours,
            installed_widgets: Vec::new(),
            luau_errors: Vec::new(),
            debug_overlay_enabled: self.debug_overlay_enabled,
            preview_active: self.preview.is_active(),
        }
    }

    /// Synchronizes all 3 lazy `Option<Box<dyn ModuleRuntime>>` slots with
    /// `app.toml [modules]`, tearing down disabled modules immediately and
    /// releasing GPU resources when zero visual consumers remain (`FR-CORE-01`).
    pub fn sync_modules_with_config(&mut self) {
        let cfg = self.store.snapshot().app.modules;
        let targets = [
            (ModuleKind::Dock, cfg.dock),
            (ModuleKind::Zones, cfg.zones),
            (ModuleKind::Widgets, cfg.widgets),
        ];

        for (kind, desired_enabled) in targets {
            let idx = module_slot_index(kind);
            let currently_running = self.modules[idx].is_some();

            if desired_enabled && !currently_running {
                let mut instance = self.factory.create(kind);
                let init_ctx = ModuleInitContext {
                    theme: Arc::clone(&self.resolved_theme),
                    topology: self.topology.clone(),
                    config: self.store.snapshot().clone(),
                };
                match instance.start(&init_ctx) {
                    Ok(()) => {
                        info!(module = instance.name(), "started lazy module");
                        self.modules[idx] = Some(instance);
                        self.outbound_events.push(IpcEvent::ModuleStateChanged {
                            module: kind,
                            enabled: true,
                            running: true,
                            paused_for_fullscreen: false,
                        });
                    }
                    Err(err) => {
                        warn!(?kind, error = %err, "lazy module start failed");
                        self.outbound_events.push(IpcEvent::ModuleStateChanged {
                            module: kind,
                            enabled: true,
                            running: false,
                            paused_for_fullscreen: false,
                        });
                    }
                }
            } else if !desired_enabled && currently_running {
                if let Some(mut instance) = self.modules[idx].take() {
                    info!(module = instance.name(), "stopping lazy module");
                    instance.stop();
                }
                if kind == ModuleKind::Zones {
                    self.zones_quick_hidden = false;
                }
                self.outbound_events.push(IpcEvent::ModuleStateChanged {
                    module: kind,
                    enabled: false,
                    running: false,
                    paused_for_fullscreen: false,
                });
            }
        }

        self.sync_gpu_lifecycle();
    }

    /// Handles a validated incoming [`IpcEnvelope`] from `session_id` (Settings UI,
    /// Shell Extension, or 2nd instance CLI) and returns immediate response
    /// envelopes (`StateSnapshot` or `CommandAck`).
    pub fn handle_ipc_envelope(
        &mut self,
        session_id: u64,
        envelope: IpcEnvelope,
        core_private_working_set_bytes: u64,
    ) -> Vec<IpcEnvelope> {
        if let Err(err) = envelope.validate() {
            return vec![IpcEnvelope::event(
                self.alloc_event_id(),
                IpcEvent::CommandAck {
                    request_id: envelope.id,
                    ok: false,
                    error: Some(err.to_string()),
                },
            )];
        }

        match envelope.message {
            IpcMessage::Command(cmd) => {
                self.handle_ipc_command(envelope.id, cmd, core_private_working_set_bytes)
            }
            IpcMessage::PreviewPatch(patch) => {
                self.handle_preview_patch(session_id, envelope.id, &patch)
            }
            IpcMessage::StateSnapshot(_) | IpcMessage::Event(_) => vec![IpcEnvelope::event(
                self.alloc_event_id(),
                IpcEvent::CommandAck {
                    request_id: envelope.id,
                    ok: false,
                    error: Some(
                        "Core Runner accepts `command` and `preview_patch` envelopes only"
                            .to_owned(),
                    ),
                },
            )],
        }
    }

    /// Handles disconnection of a Named Pipe client session, automatically
    /// reverting any uncommitted ephemeral `PreviewPatch` owned by that session
    /// (`TECHNICAL_DESIGN.md` §8).
    pub fn on_ipc_session_disconnected(&mut self, session_id: u64) {
        if self.preview.revert_for_session(session_id) {
            info!(
                session_id,
                "reverted uncommitted PreviewPatch on pipe disconnect"
            );
            self.recompute_theme_and_notify(false);
            self.outbound_events.push(IpcEvent::PreviewReverted {
                reason: "settings pipe disconnected before commit".to_owned(),
            });
        }
    }

    /// Processes a debounced filesystem [`WatchEvent`] from `ijad-config::ConfigWatcher`.
    pub fn handle_config_watch_event(&mut self, event: WatchEvent) {
        match event {
            WatchEvent::ExternalChange { kind, .. } => {
                self.reload_config_kind(kind);
            }
            WatchEvent::Removed { kind, path } => {
                warn!(?kind, path = %path.display(), "config file removed externally; preserving last-known-good state");
            }
            WatchEvent::Error(msg) => {
                warn!(error = %msg, "config watcher emitted non-fatal error");
            }
        }
    }

    /// Applies a reactive OS appearance change (`UISettings`, High Contrast,
    /// Reduced Motion, Transparency Effects, Battery Saver) to Layer 2 of the
    /// Flavour cascade and notifies active modules immediately.
    pub fn handle_os_appearance_change(&mut self, new_state: OsAppearanceState) -> bool {
        if self.os_appearance == new_state {
            return false;
        }
        self.os_appearance = new_state;
        self.recompute_theme_and_notify(false);
        true
    }

    /// Updates physical monitor EDID topology after `WM_DISPLAYCHANGE` and
    /// notifies active modules + Settings UI peers.
    pub fn handle_monitors_changed(&mut self, topology: DisplayTopologySnapshot) -> bool {
        if self.topology == topology {
            return false;
        }
        info!(
            monitors = topology.monitors.len(),
            fingerprint = %topology.fingerprint,
            "monitor topology updated"
        );
        self.topology = topology;
        for module in self.modules.iter_mut().flatten() {
            module.on_monitors_changed(&self.topology);
        }
        self.outbound_events.push(IpcEvent::MonitorsChanged {
            topology_fingerprint: self.topology.fingerprint.clone(),
            monitors: self.topology.monitors.clone(),
        });
        if self.debug_overlay_enabled {
            self.side_effects
                .push(HostSideEffect::SyncDebugOverlay { enabled: true });
        }
        true
    }

    /// Processes a Hybrid Per-Monitor Fullscreen evaluation report, honoring
    /// `app.toml [fullscreen_pause].enabled` and `scope` (`per_monitor` vs
    /// `all_monitors`).
    pub fn handle_fullscreen_report(
        &mut self,
        report: &HybridFullscreenReport,
    ) -> Vec<FullscreenChanged> {
        let pause_cfg = self.store.snapshot().app.fullscreen_pause.clone();
        let was_any_paused = self.is_fullscreen_paused();

        let raw_transitions = if pause_cfg.enabled {
            self.fullscreen_tracker.update(report)
        } else {
            let empty_report = HybridFullscreenReport {
                notification_state: report.notification_state,
                per_monitor: Vec::new(),
            };
            self.fullscreen_tracker.update(&empty_report)
        };

        if raw_transitions.is_empty() {
            return Vec::new();
        }

        let effective_transitions = match pause_cfg.scope {
            FullscreenPauseScope::PerMonitor => raw_transitions,
            FullscreenPauseScope::AllMonitors => {
                let now_any = self.fullscreen_tracker.any_fullscreen();
                if now_any == was_any_paused {
                    Vec::new()
                } else {
                    let trigger_reason = raw_transitions
                        .first()
                        .map_or(FullscreenReason::None, |t| t.reason);
                    let trigger_win = raw_transitions.first().and_then(|t| t.trigger_window);
                    self.topology
                        .monitors
                        .iter()
                        .map(|mon| FullscreenChanged {
                            monitor_key: mon.key.clone(),
                            active: now_any,
                            reason: if now_any {
                                trigger_reason
                            } else {
                                FullscreenReason::None
                            },
                            trigger_window: if now_any { trigger_win } else { None },
                        })
                        .collect()
                }
            }
        };

        for transition in &effective_transitions {
            debug!(
                monitor = %transition.monitor_key,
                active = transition.active,
                reason = ?transition.reason,
                "fullscreen auto-pause transition"
            );
            for module in self.modules.iter_mut().flatten() {
                module.on_fullscreen_changed(transition);
            }
        }

        let now_any_paused = self.is_fullscreen_paused();
        if now_any_paused != was_any_paused {
            self.side_effects.push(HostSideEffect::UpdateTrayTooltip {
                tooltip: self.tray_tooltip(),
            });
            for kind in [ModuleKind::Dock, ModuleKind::Zones, ModuleKind::Widgets] {
                if let Some(module) = &self.modules[module_slot_index(kind)] {
                    self.outbound_events.push(IpcEvent::ModuleStateChanged {
                        module: kind,
                        enabled: true,
                        running: true,
                        paused_for_fullscreen: module.is_paused_for_fullscreen(),
                    });
                }
            }
        }

        effective_transitions
    }

    /// Executes a user selection from the System Tray context menu.
    pub fn handle_tray_action(&mut self, action: TrayAction) {
        match action {
            TrayAction::ToggleModule(kind) => {
                let current = self.is_module_enabled_in_config(kind);
                let _ = self.set_module_enabled(kind, !current);
            }
            TrayAction::SelectFlavour(flavour_id) => {
                let _ = self.set_active_flavour(flavour_id);
            }
            TrayAction::QuickHideZones => {
                self.toggle_quick_hide_zones(None);
            }
            TrayAction::ReloadConfig => {
                self.reload_all_configs();
            }
            TrayAction::ToggleDebugOverlay => {
                self.set_debug_overlay_enabled(!self.debug_overlay_enabled);
            }
            TrayAction::OpenConfigFolder => {
                self.side_effects.push(HostSideEffect::OpenConfigFolder);
            }
            TrayAction::OpenLogsFolder => {
                self.side_effects.push(HostSideEffect::OpenLogsFolder);
            }
            TrayAction::OpenSettings => {
                self.side_effects
                    .push(HostSideEffect::LaunchSettings { page: None });
            }
            TrayAction::Exit => {
                self.request_shutdown();
            }
        }
    }

    /// Executes a registered zero-hook global hotkey action (`WM_HOTKEY`).
    pub fn handle_hotkey_action(&mut self, action: HotkeyAction) {
        match action {
            HotkeyAction::ToggleDock => {
                let current = self.store.snapshot().app.modules.dock;
                let _ = self.set_module_enabled(ModuleKind::Dock, !current);
            }
            HotkeyAction::QuickHideZones => {
                self.toggle_quick_hide_zones(None);
            }
            HotkeyAction::OpenSettings => {
                self.side_effects
                    .push(HostSideEffect::LaunchSettings { page: None });
            }
        }
    }

    /// Toggles `--debug-overlay` visibility, updating GPU lifecycle tracking
    /// and emitting [`HostSideEffect::SyncDebugOverlay`].
    pub fn set_debug_overlay_enabled(&mut self, enabled: bool) {
        if self.debug_overlay_enabled == enabled {
            return;
        }
        self.debug_overlay_enabled = enabled;
        self.sync_gpu_lifecycle();
        self.side_effects
            .push(HostSideEffect::SyncDebugOverlay { enabled });
    }

    /// Initiates graceful Core Runner teardown: stops and drops every active
    /// module and releases GPU residency.
    pub fn shutdown(&mut self) {
        self.shutdown_requested = true;
        for slot in &mut self.modules {
            if let Some(mut module) = slot.take() {
                info!(module = module.name(), "shutting down module");
                module.stop();
            }
        }
        self.debug_overlay_enabled = false;
        self.sync_gpu_lifecycle();
    }

    fn request_shutdown(&mut self) {
        self.shutdown_requested = true;
        self.side_effects.push(HostSideEffect::RequestShutdown);
    }

    fn handle_ipc_command(
        &mut self,
        request_id: u64,
        cmd: IpcCommand,
        core_private_working_set_bytes: u64,
    ) -> Vec<IpcEnvelope> {
        match cmd {
            IpcCommand::RequestStateSnapshot => {
                let snapshot = self.build_state_snapshot(core_private_working_set_bytes);
                vec![IpcEnvelope::state_snapshot(self.alloc_event_id(), snapshot)]
            }
            IpcCommand::SetModuleEnabled { module, enabled } => {
                let res = self.set_module_enabled(module, enabled);
                vec![self.ack(request_id, res)]
            }
            IpcCommand::SetActiveFlavour { flavour_id } => {
                let res = self.set_active_flavour(flavour_id);
                vec![self.ack(request_id, res)]
            }
            IpcCommand::PinToDock { dock_id, path } => {
                let res = self.pin_to_dock(dock_id.as_ref().map(|d| d.0.as_str()), &path);
                vec![self.ack(request_id, res)]
            }
            IpcCommand::CreateFolderPortal { path, title } => {
                let res = self.create_folder_portal(&path, title.as_deref());
                vec![self.ack(request_id, res)]
            }
            IpcCommand::QuickHideZones { hidden } => {
                self.toggle_quick_hide_zones(hidden);
                vec![self.ack(request_id, Ok(()))]
            }
            IpcCommand::ReloadConfig => {
                self.reload_all_configs();
                vec![self.ack(request_id, Ok(()))]
            }
            IpcCommand::FocusSettings { page } => {
                self.side_effects
                    .push(HostSideEffect::LaunchSettings { page });
                vec![self.ack(request_id, Ok(()))]
            }
            IpcCommand::RevertPreview => {
                if self.preview.revert() {
                    self.recompute_theme_and_notify(false);
                    self.outbound_events.push(IpcEvent::PreviewReverted {
                        reason: "explicit RevertPreview command".to_owned(),
                    });
                }
                vec![self.ack(request_id, Ok(()))]
            }
            IpcCommand::ToggleDebugOverlay { enabled } => {
                let next = enabled.unwrap_or(!self.debug_overlay_enabled);
                self.set_debug_overlay_enabled(next);
                vec![self.ack(request_id, Ok(()))]
            }
            IpcCommand::Shutdown => {
                self.request_shutdown();
                vec![self.ack(request_id, Ok(()))]
            }
        }
    }

    fn handle_preview_patch(
        &mut self,
        session_id: u64,
        request_id: u64,
        patch: &PreviewPatch,
    ) -> Vec<IpcEnvelope> {
        let start = Instant::now();
        if self.preview.apply(session_id, patch, &self.clock) {
            self.recompute_theme_and_notify(true);
            let elapsed_ms = start.elapsed().as_millis().min(u128::from(u32::MAX)) as u32;
            self.outbound_events.push(IpcEvent::FlavourApplied {
                flavour_id: self.effective_flavour_id(),
                preview: true,
                swap_duration_ms: Some(elapsed_ms),
            });
        }
        vec![self.ack(request_id, Ok(()))]
    }

    fn set_module_enabled(&mut self, kind: ModuleKind, enabled: bool) -> Result<(), String> {
        let mut app = self.store.snapshot().app.clone();
        match kind {
            ModuleKind::Dock => app.modules.dock = enabled,
            ModuleKind::Zones => app.modules.zones = enabled,
            ModuleKind::Widgets => app.modules.widgets = enabled,
        }
        self.store.save_app(&app).map_err(|err| err.to_string())?;
        self.sync_modules_with_config();
        Ok(())
    }

    fn set_active_flavour(&mut self, flavour_id: FlavourId) -> Result<(), String> {
        let start = Instant::now();
        let mut app = self.store.snapshot().app.clone();
        app.active_flavour = flavour_id.clone();
        self.store.save_app(&app).map_err(|err| err.to_string())?;

        // Committing a flavour supersedes any ephemeral preview.
        let _ = self.preview.revert();
        self.recompute_theme_and_notify(false);
        let elapsed_ms = start.elapsed().as_millis().min(u128::from(u32::MAX)) as u32;
        self.outbound_events.push(IpcEvent::FlavourApplied {
            flavour_id,
            preview: false,
            swap_duration_ms: Some(elapsed_ms),
        });
        Ok(())
    }

    fn pin_to_dock(&mut self, dock_id: Option<&str>, path: &str) -> Result<(), String> {
        let mut docks = self.store.snapshot().docks.clone();
        let target = if let Some(id) = dock_id {
            docks
                .docks
                .iter_mut()
                .find(|d| d.id.0 == id)
                .ok_or_else(|| format!("unknown dock_id `{id}`"))?
        } else {
            docks
                .docks
                .first_mut()
                .ok_or_else(|| "no configured docks available".to_owned())?
        };

        let item = if path.to_ascii_lowercase().ends_with(".lnk") {
            DockItemConfig::Shortcut {
                path: path.to_owned(),
                label: None,
            }
        } else {
            DockItemConfig::Executable {
                path: path.to_owned(),
                args: Vec::new(),
                label: None,
                icon_override: None,
            }
        };
        target.items.push(item);

        self.store
            .save_docks(&docks)
            .map_err(|err| err.to_string())?;
        self.notify_modules_config_reloaded();
        Ok(())
    }

    fn create_folder_portal(&mut self, path: &str, title: Option<&str>) -> Result<(), String> {
        let mut zones = self.store.snapshot().zones_rules.clone();
        let derived_title = title
            .map(str::trim)
            .filter(|t| !t.is_empty())
            .map(ToOwned::to_owned)
            .unwrap_or_else(|| {
                std::path::Path::new(path)
                    .file_name()
                    .and_then(|n| n.to_str())
                    .filter(|s| !s.is_empty())
                    .unwrap_or("Folder Portal")
                    .to_owned()
            });

        let portal_num = zones.zones.len() + 1;
        let id = ZoneId(format!("portal-{portal_num}"));
        zones.zones.push(ZoneDefinition {
            id,
            title: derived_title,
            kind: ZoneKind::Portal,
            portal_path: Some(path.to_owned()),
            catch_all: false,
            sort_by: ijad_config::ZoneSortBy::Name,
            sort_descending: false,
            auto_rules: Vec::new(),
            manual_overrides: Vec::new(),
            theme_overrides: None,
        });

        self.store
            .save_zones_rules(&zones)
            .map_err(|err| err.to_string())?;
        self.notify_modules_config_reloaded();
        Ok(())
    }

    fn toggle_quick_hide_zones(&mut self, explicit: Option<bool>) {
        let next = explicit.unwrap_or(!self.zones_quick_hidden);
        self.zones_quick_hidden = next;
        if let Some(zones) = &mut self.modules[module_slot_index(ModuleKind::Zones)] {
            zones.on_quick_hide(Some(next));
        }
    }

    fn reload_all_configs(&mut self) {
        for kind in [
            ConfigFileKind::App,
            ConfigFileKind::Theme,
            ConfigFileKind::Docks,
            ConfigFileKind::ZonesRules,
            ConfigFileKind::Widgets,
            ConfigFileKind::MachineLayout,
        ] {
            if self.store.paths().path_for(kind).is_file() {
                self.reload_config_kind(kind);
            }
        }
    }

    fn reload_config_kind(&mut self, kind: ConfigFileKind) {
        match self.store.reload_kind(kind) {
            ReloadOutcome::SkippedSelfWrite { .. } => {
                debug!(?kind, "skipped self-write config watcher notification");
            }
            ReloadOutcome::Reloaded { migrated, .. } => {
                info!(?kind, migrated, "hot-reloaded configuration file");
                match kind {
                    ConfigFileKind::App => {
                        self.sync_locale();
                        self.sync_modules_with_config();
                        self.recompute_theme_and_notify(false);
                        self.side_effects.push(HostSideEffect::SyncHotkeys);
                        self.side_effects.push(HostSideEffect::UpdateTrayTooltip {
                            tooltip: self.tray_tooltip(),
                        });
                    }
                    ConfigFileKind::Theme => {
                        self.recompute_theme_and_notify(false);
                    }
                    ConfigFileKind::Docks
                    | ConfigFileKind::ZonesRules
                    | ConfigFileKind::Widgets
                    | ConfigFileKind::MachineLayout
                    | ConfigFileKind::Bootstrap
                    | ConfigFileKind::RuntimeState => {}
                }
                self.notify_modules_config_reloaded();
            }
            ReloadOutcome::ErrorPreservedPrevious { diagnostic, .. } => {
                let file_name = diagnostic
                    .path
                    .file_name()
                    .and_then(|n| n.to_str())
                    .unwrap_or("config.toml")
                    .to_owned();
                let formatted = if let Some(span) = diagnostic.span {
                    let line_str = span.line.to_string();
                    self.l10n.format(
                        "tray-diag-config-error",
                        &[
                            ("file", FluentValue::from(file_name.as_str())),
                            ("line", FluentValue::from(line_str.as_str())),
                            ("message", FluentValue::from(diagnostic.message.as_str())),
                        ],
                    )
                } else {
                    self.l10n.format(
                        "tray-diag-config-error-noline",
                        &[
                            ("file", FluentValue::from(file_name.as_str())),
                            ("message", FluentValue::from(diagnostic.message.as_str())),
                        ],
                    )
                };
                warn!("{formatted}");
                self.last_diagnostic = Some(formatted);
                self.outbound_events.push(IpcEvent::ConfigError {
                    file: file_name,
                    line: diagnostic.span.map(|s| s.line as u32),
                    column: diagnostic.span.map(|s| s.column as u32),
                    msg: diagnostic.message,
                });
            }
        }
    }

    fn sync_locale(&mut self) {
        let configured = self
            .cli_locale_override
            .as_deref()
            .unwrap_or(&self.store.snapshot().app.locale);
        let next = SupportedLocale::resolve(configured, self.os_locale.as_deref());
        self.l10n.set_locale(next);
    }

    fn recompute_theme_and_notify(&mut self, _is_preview: bool) {
        self.resolved_theme = compute_theme(
            &self.flavours,
            &self.store,
            &self.os_appearance,
            &self.preview,
        );
        for module in self.modules.iter_mut().flatten() {
            module.on_theme_changed(&self.resolved_theme);
        }
        if self.debug_overlay_enabled {
            self.side_effects
                .push(HostSideEffect::SyncDebugOverlay { enabled: true });
        }
    }

    fn notify_modules_config_reloaded(&mut self) {
        let snapshot = self.store.snapshot().clone();
        for module in self.modules.iter_mut().flatten() {
            module.on_config_reloaded(&snapshot);
        }
    }

    fn sync_gpu_lifecycle(&mut self) {
        let any_visual =
            self.debug_overlay_enabled || self.modules.iter().flatten().any(|m| m.needs_gpu());
        let _ = self.gpu_lifecycle.sync(any_visual);
    }

    fn collect_module_statuses(&self) -> Vec<ModuleStatus> {
        let cfg = self.store.snapshot().app.modules;
        [
            (ModuleKind::Dock, cfg.dock),
            (ModuleKind::Zones, cfg.zones),
            (ModuleKind::Widgets, cfg.widgets),
        ]
        .into_iter()
        .map(
            |(kind, enabled)| match &self.modules[module_slot_index(kind)] {
                Some(module) => module.status(enabled),
                None => ModuleStatus {
                    module: kind,
                    enabled,
                    running: false,
                    paused_for_fullscreen: false,
                    estimated_ram_bytes: 0,
                },
            },
        )
        .collect()
    }

    fn is_module_enabled_in_config(&self, kind: ModuleKind) -> bool {
        let m = self.store.snapshot().app.modules;
        match kind {
            ModuleKind::Dock => m.dock,
            ModuleKind::Zones => m.zones,
            ModuleKind::Widgets => m.widgets,
        }
    }

    fn effective_flavour_id(&self) -> FlavourId {
        self.preview
            .active_flavour()
            .cloned()
            .unwrap_or_else(|| self.store.snapshot().app.active_flavour.clone())
    }

    fn alloc_event_id(&mut self) -> u64 {
        let id = self.next_event_id;
        self.next_event_id = self.next_event_id.saturating_add(1);
        id
    }

    fn ack(&mut self, request_id: u64, res: Result<(), String>) -> IpcEnvelope {
        let (ok, error) = match res {
            Ok(()) => (true, None),
            Err(err) => (false, Some(err)),
        };
        IpcEnvelope::event(
            self.alloc_event_id(),
            IpcEvent::CommandAck {
                request_id,
                ok,
                error,
            },
        )
    }
}

fn compute_theme(
    registry: &FlavourRegistry,
    store: &ConfigStore,
    os_state: &OsAppearanceState,
    preview: &PreviewState,
) -> Arc<ResolvedTheme> {
    let app = &store.snapshot().app;
    let active_flavour = preview.active_flavour().unwrap_or(&app.active_flavour);
    let global_overrides = preview.merged_global_overrides(&store.snapshot().theme.overrides);
    let module_overrides = ThemeOverrides::default();

    resolve_theme(&ThemeResolveInput {
        registry,
        active_flavour,
        color_mode: app.color_mode,
        accent_source: app.accent_source,
        os_state,
        global_overrides: &global_overrides,
        module_overrides: &module_overrides,
    })
}
