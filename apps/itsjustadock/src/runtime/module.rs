//! Lazy [`ModuleRuntime`] trait, [`ModuleFactory`], Phase-0 placeholder
//! implementations, and GPU lifecycle tracking (`FR-CORE-01`, `RESEARCH.md`
//! line 163).

use std::sync::Arc;

use ijad_config::ConfigSnapshot;
use ijad_core::ModuleKind;
use ijad_flavour::ResolvedTheme;
use ijad_ipc::ModuleStatus;
use ijad_win32::{DisplayTopologySnapshot, FullscreenChanged};
use thiserror::Error;

/// Typed error returned when initializing or starting a feature module fails.
#[derive(Debug, Error, Clone, PartialEq, Eq)]
pub enum ModuleError {
    /// Module failed during initialization.
    #[error("failed to start module `{module:?}`: {reason}")]
    StartFailed {
        /// Module that failed to start.
        module: ModuleKind,
        /// Human-readable error detail.
        reason: String,
    },
}

/// Immutable startup context passed to [`ModuleRuntime::start`].
#[derive(Debug, Clone)]
pub struct ModuleInitContext {
    /// Current 5-layer resolved Multi-HIG theme.
    pub theme: Arc<ResolvedTheme>,
    /// Current physical monitor EDID topology snapshot.
    pub topology: DisplayTopologySnapshot,
    /// Current last-known-good configuration snapshot.
    pub config: ConfigSnapshot,
}

/// Unified lifecycle contract for the 3 independent lazy-loaded `ItsJustADock`
/// feature modules (`Dock`, `Desktop Zones`, and `Widgets`).
///
/// Disabled modules occupy `Option<Box<dyn ModuleRuntime>>::None` in the Core
/// Runner orchestrator (`~0 MB` delta RAM, zero threads, zero GPU surfaces).
pub trait ModuleRuntime: Send {
    /// Returns which feature module this runtime implements.
    fn kind(&self) -> ModuleKind;

    /// Returns a static diagnostic identifier for logging and tracing.
    fn name(&self) -> &'static str;

    /// Initializes the module's internal state and OS resources.
    fn start(&mut self, ctx: &ModuleInitContext) -> Result<(), ModuleError>;

    /// Deterministically tears down all module HWNDs, workers, and GPU handles.
    fn stop(&mut self);

    /// Applies an updated 5-layer [`ResolvedTheme`] (`< 100 ms` live swap).
    fn on_theme_changed(&mut self, theme: &Arc<ResolvedTheme>);

    /// Adapts placements and DPI scaling to a new EDID monitor topology.
    fn on_monitors_changed(&mut self, topology: &DisplayTopologySnapshot);

    /// Reacts to Hybrid Per-Monitor Fullscreen Auto-Pause transitions (`< 200 ms`).
    fn on_fullscreen_changed(&mut self, event: &FullscreenChanged);

    /// Reacts to a validated hot-reloaded [`ConfigSnapshot`].
    fn on_config_reloaded(&mut self, snapshot: &ConfigSnapshot);

    /// Handles Desktop Zones Quick-Hide toggles (`None` toggles, `Some(v)` sets).
    fn on_quick_hide(&mut self, _hidden: Option<bool>) {}

    /// Returns whether this module currently holds live GPU surfaces requiring a
    /// shared `GfxContext`.
    fn needs_gpu(&self) -> bool;

    /// Returns whether this module is currently paused due to Fullscreen Auto-Pause.
    fn is_paused_for_fullscreen(&self) -> bool;

    /// Returns `true` while an active spring/magnification animation requires VSync pacing.
    fn has_active_animations(&self) -> bool {
        false
    }

    /// Returns the estimated private RAM footprint attributable to this module, in bytes.
    fn estimated_ram_bytes(&self) -> u64;

    /// Builds an [`ijad_ipc::ModuleStatus`] report for `StateSnapshot`.
    fn status(&self, enabled: bool) -> ModuleStatus {
        ModuleStatus {
            module: self.kind(),
            enabled,
            running: true,
            paused_for_fullscreen: self.is_paused_for_fullscreen(),
            estimated_ram_bytes: self.estimated_ram_bytes(),
        }
    }
}

/// Abstract factory instantiating [`ModuleRuntime`] instances lazily only when
/// their corresponding `[modules]` flag transitions to `true`.
pub trait ModuleFactory: Send {
    /// Creates an unstarted [`ModuleRuntime`] for `kind`.
    fn create(&self, kind: ModuleKind) -> Box<dyn ModuleRuntime>;
}

/// Phase-0 lightweight runtime factory creating zero-GPU, zero-thread lifecycle
/// hosts for Dock, Desktop Zones, and Widgets until Phases 1–3 wire the full
/// feature crates (`ijad-dock`, `ijad-zones`, `ijad-widgets`).
#[derive(Debug, Default, Clone, Copy)]
pub struct Phase0ModuleFactory;

impl ModuleFactory for Phase0ModuleFactory {
    fn create(&self, kind: ModuleKind) -> Box<dyn ModuleRuntime> {
        Box::new(Phase0ModuleHost::new(kind))
    }
}

/// Minimal Phase-0 `ModuleRuntime` implementation tracking lifecycle state,
/// active theme, EDID topology, fullscreen pause, and Quick-Hide transitions
/// with zero background threads and zero GPU allocation.
#[derive(Debug)]
pub struct Phase0ModuleHost {
    kind: ModuleKind,
    running: bool,
    paused_for_fullscreen: bool,
    quick_hidden: bool,
    active_flavour: ijad_core::FlavourId,
    monitor_count: usize,
}

impl Phase0ModuleHost {
    /// Creates an unstarted Phase-0 module host for `kind`.
    #[must_use]
    pub fn new(kind: ModuleKind) -> Self {
        Self {
            kind,
            running: false,
            paused_for_fullscreen: false,
            quick_hidden: false,
            active_flavour: ijad_core::FlavourId::fluent(),
            monitor_count: 0,
        }
    }
}

impl ModuleRuntime for Phase0ModuleHost {
    fn kind(&self) -> ModuleKind {
        self.kind
    }

    fn name(&self) -> &'static str {
        match self.kind {
            ModuleKind::Dock => "dock-phase0",
            ModuleKind::Zones => "zones-phase0",
            ModuleKind::Widgets => "widgets-phase0",
        }
    }

    fn start(&mut self, ctx: &ModuleInitContext) -> Result<(), ModuleError> {
        self.running = true;
        self.active_flavour = ctx.theme.flavour_id.clone();
        self.monitor_count = ctx.topology.monitors.len();
        Ok(())
    }

    fn stop(&mut self) {
        self.running = false;
        self.paused_for_fullscreen = false;
    }

    fn on_theme_changed(&mut self, theme: &Arc<ResolvedTheme>) {
        self.active_flavour = theme.flavour_id.clone();
    }

    fn on_monitors_changed(&mut self, topology: &DisplayTopologySnapshot) {
        self.monitor_count = topology.monitors.len();
    }

    fn on_fullscreen_changed(&mut self, event: &FullscreenChanged) {
        self.paused_for_fullscreen = event.active;
    }

    fn on_config_reloaded(&mut self, _snapshot: &ConfigSnapshot) {}

    fn on_quick_hide(&mut self, hidden: Option<bool>) {
        if self.kind == ModuleKind::Zones {
            self.quick_hidden = hidden.unwrap_or(!self.quick_hidden);
        }
    }

    fn needs_gpu(&self) -> bool {
        false
    }

    fn is_paused_for_fullscreen(&self) -> bool {
        self.paused_for_fullscreen
    }

    fn estimated_ram_bytes(&self) -> u64 {
        0
    }
}

/// Deterministic tracker enforcing `FR-CORE-01`: GPU resources are acquired
/// lazily when any active visual consumer (module or `--debug-overlay`) needs
/// them and released immediately when all visual consumers turn OFF.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct GpuLifecycleState {
    acquired: bool,
    acquire_count: u64,
    release_count: u64,
}

impl GpuLifecycleState {
    /// Updates GPU residency based on whether any visual consumer currently
    /// requires a live GPU device. Returns `Some(true)` on lazy acquisition,
    /// `Some(false)` on idle teardown, or `None` if unchanged.
    pub fn sync(&mut self, any_visual_consumer_active: bool) -> Option<bool> {
        match (self.acquired, any_visual_consumer_active) {
            (false, true) => {
                self.acquired = true;
                self.acquire_count = self.acquire_count.saturating_add(1);
                Some(true)
            }
            (true, false) => {
                self.acquired = false;
                self.release_count = self.release_count.saturating_add(1);
                Some(false)
            }
            _ => None,
        }
    }

    /// Returns `true` if a GPU device should currently be resident.
    #[must_use]
    pub const fn is_acquired(&self) -> bool {
        self.acquired
    }

    /// Total number of lazy GPU acquisitions observed.
    #[must_use]
    pub const fn acquire_count(&self) -> u64 {
        self.acquire_count
    }

    /// Total number of all-modules-OFF GPU releases observed.
    #[must_use]
    pub const fn release_count(&self) -> u64 {
        self.release_count
    }
}

/// Maps [`ModuleKind`] to a fixed slot index (`0..3`) in the orchestrator array.
#[must_use]
pub const fn module_slot_index(kind: ModuleKind) -> usize {
    match kind {
        ModuleKind::Dock => 0,
        ModuleKind::Zones => 1,
        ModuleKind::Widgets => 2,
    }
}
