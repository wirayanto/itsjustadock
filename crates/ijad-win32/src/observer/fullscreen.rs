//! Hybrid Per-Monitor Fullscreen Auto-Pause, cloak filtering, Dock Intellihide,
//! and Breeze Auto De-Float evaluators (`docs/TECHNICAL_DESIGN.md` §5.2 &
//! `docs/RESEARCH.md` Topic 35).
//!
//! Combines `SHQueryUserNotificationState()` with geometric
//! `DWMWA_EXTENDED_FRAME_BOUNDS` vs `MonitorInfo::bounds_px` per physical monitor,
//! ignoring `Progman`, `WorkerW`, `Shell_TrayWnd`, self-owned windows,
//! `DWMWA_CLOAKED != 0` windows, tool windows, and user-whitelisted processes.

use std::collections::BTreeMap;

use ijad_core::{MonitorInfo, MonitorKey, RectPx, ScreenEdge, WindowId};

/// `DWM_CLOAKED_APP` (`0x1`): window cloaked by its owning application.
pub const DWM_CLOAKED_APP_BIT: u32 = 0x0000_0001;
/// `DWM_CLOAKED_SHELL` (`0x2`): window cloaked by Windows Shell (e.g., inactive Virtual Desktop).
pub const DWM_CLOAKED_SHELL_BIT: u32 = 0x0000_0002;
/// `DWM_CLOAKED_INHERITED` (`0x4`): cloak state inherited from owner window.
pub const DWM_CLOAKED_INHERITED_BIT: u32 = 0x0000_0004;

/// Desktop wallpaper/shell host window classes (`Win + D` Z-order targets).
pub const DESKTOP_SHELL_CLASSES: &[&str] = &["Progman", "WorkerW"];

/// Built-in Windows shell/system window classes excluded from fullscreen,
/// Intellihide, and Breeze Auto De-Float detection.
pub const DEFAULT_IGNORED_WINDOW_CLASSES: &[&str] = &[
    "Progman",
    "WorkerW",
    "Shell_TrayWnd",
    "Shell_SecondaryTrayWnd",
    "NotifyIconOverflowWindow",
    "TopLevelOverflowWindow",
    "TaskListThumbnailWnd",
    "MultitaskingViewFrame",
    "ForegroundStaging",
    "EdgeUiInputTopWndClass",
    "EdgeUiInputWndClass",
];

/// Returns `true` if `class_name` identifies the Windows desktop host
/// (`Progman` or `WorkerW`), used both to ignore desktop wallpaper windows in
/// fullscreen checks and for `Win + D` Z-order transitions (`P2-02`).
#[must_use]
pub fn is_desktop_shell_class(class_name: &str) -> bool {
    let trimmed = class_name.trim();
    DESKTOP_SHELL_CLASSES
        .iter()
        .any(|cls| cls.eq_ignore_ascii_case(trimmed))
}

/// Returns `true` if `class_name` belongs to Windows Shell infrastructure
/// (`Progman`, `WorkerW`, `Shell_TrayWnd`, etc.) that must never trigger
/// Fullscreen Auto-Pause, Intellihide, or Breeze Auto De-Float.
#[must_use]
pub fn is_ignored_system_class(class_name: &str) -> bool {
    let trimmed = class_name.trim();
    DEFAULT_IGNORED_WINDOW_CLASSES
        .iter()
        .any(|cls| cls.eq_ignore_ascii_case(trimmed))
}

/// Returns `true` if a `DWMWA_CLOAKED` attribute bitmask indicates the window is
/// cloaked (hidden on another Virtual Desktop or suspended UWP app).
#[must_use]
pub const fn is_window_cloaked(cloaked_flags: u32) -> bool {
    cloaked_flags != 0
}

/// Cross-platform representation of Win32 `QUERY_USER_NOTIFICATION_STATE`
/// returned by `SHQueryUserNotificationState`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub enum UserNotificationState {
    /// `QUNS_NOT_PRESENT` (`1`): screen saver, locked workstation, or user away.
    NotPresent,
    /// `QUNS_BUSY` (`2`): full-screen non-D3D app or presentation running.
    Busy,
    /// `QUNS_RUNNING_D3D_FULL_SCREEN` (`3`): exclusive Direct3D full-screen app/game.
    RunningD3dFullScreen,
    /// `QUNS_PRESENTATION_MODE` (`4`): Windows Presentation Settings active.
    PresentationMode,
    /// `QUNS_ACCEPTS_NOTIFICATIONS` (`5`): normal desktop; notifications allowed.
    #[default]
    AcceptsNotifications,
    /// `QUNS_QUIET_TIME` (`6`): quiet-time window (first hour after logon).
    QuietTime,
    /// `QUNS_APP` (`7`): Windows Store app active.
    App,
    /// Unrecognized future `QUERY_USER_NOTIFICATION_STATE` integer value.
    Unknown(i32),
}

impl UserNotificationState {
    /// Converts a raw Win32 `QUERY_USER_NOTIFICATION_STATE` integer into
    /// [`UserNotificationState`].
    #[must_use]
    pub const fn from_raw(raw: i32) -> Self {
        match raw {
            1 => Self::NotPresent,
            2 => Self::Busy,
            3 => Self::RunningD3dFullScreen,
            4 => Self::PresentationMode,
            5 => Self::AcceptsNotifications,
            6 => Self::QuietTime,
            7 => Self::App,
            other => Self::Unknown(other),
        }
    }

    /// Returns `true` for states that signal fullscreen / presentation activity
    /// (`QUNS_RUNNING_D3D_FULL_SCREEN`, `QUNS_BUSY`, `QUNS_PRESENTATION_MODE`).
    #[must_use]
    pub const fn is_fullscreen_signal(self) -> bool {
        matches!(
            self,
            Self::RunningD3dFullScreen | Self::Busy | Self::PresentationMode
        )
    }

    /// Returns `true` for exclusive Direct3D fullscreen or OS Presentation Mode
    /// where a standard visible foreground HWND may not map cleanly to a GDI rect.
    #[must_use]
    pub const fn is_exclusive_d3d_or_presentation(self) -> bool {
        matches!(self, Self::RunningD3dFullScreen | Self::PresentationMode)
    }
}

/// Which signal(s) triggered fullscreen auto-pause on a monitor.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub enum FullscreenReason {
    /// Monitor has no active fullscreen session.
    #[default]
    None,
    /// Geometric borderless fullscreen (`DWMWA_EXTENDED_FRAME_BOUNDS` covers `rcMonitor`).
    GeometricBorderless,
    /// OS `SHQueryUserNotificationState()` fullscreen/presentation signal.
    UserNotificationState,
    /// Both geometric coverage and `SHQueryUserNotificationState()` are active.
    Both,
}

impl FullscreenReason {
    /// Combines geometric and user-notification signals into a single reason.
    #[must_use]
    pub const fn combine(geometric: bool, quns: bool) -> Self {
        match (geometric, quns) {
            (false, false) => Self::None,
            (true, false) => Self::GeometricBorderless,
            (false, true) => Self::UserNotificationState,
            (true, true) => Self::Both,
        }
    }

    /// Returns `true` if any fullscreen signal is active.
    #[must_use]
    pub const fn is_active(self) -> bool {
        !matches!(self, Self::None)
    }
}

/// Immutable snapshot of a top-level Win32 window evaluated by the shared
/// observer (fullscreen auto-pause, Dock Intellihide, and Breeze Auto De-Float).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ObservedWindowSnapshot {
    /// Native top-level `HWND` wrapped as an opaque [`WindowId`].
    pub hwnd: WindowId,
    /// Owning process ID (`GetWindowThreadProcessId`).
    pub process_id: u32,
    /// Win32 window class name (`GetClassNameW`).
    pub class_name: String,
    /// Optional executable basename (e.g., `"obs64.exe"`) queried with
    /// `PROCESS_QUERY_LIMITED_INFORMATION` only when process whitelisting is used.
    pub process_name: Option<String>,
    /// `IsWindowVisible(hwnd)`.
    pub visible: bool,
    /// `IsIconic(hwnd)`.
    pub minimized: bool,
    /// `IsZoomed(hwnd)`.
    pub maximized: bool,
    /// Raw `DWMWA_CLOAKED` bitmask (`0` = uncloaked).
    pub cloaked: u32,
    /// `true` when `WS_EX_TOOLWINDOW` is set without `WS_EX_APPWINDOW`.
    pub is_tool_window: bool,
    /// Visible extended frame rectangle (`DWMWA_EXTENDED_FRAME_BOUNDS`, falling
    /// back to `GetWindowRect` if DWM is unavailable).
    pub extended_frame_bounds: RectPx,
    /// Stable [`MonitorKey`] of the monitor containing this window, if resolved.
    pub monitor_key: Option<MonitorKey>,
    /// `true` if `hwnd == GetForegroundWindow()`.
    pub is_foreground: bool,
}

/// Policy configuration controlling Hybrid Per-Monitor Fullscreen Auto-Pause
/// and shared observer filtering.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FullscreenEvaluationConfig {
    /// Current Core Runner PID — all self-owned windows are always ignored.
    pub self_process_id: u32,
    /// Explicit additional HWNDs to ignore (e.g., auxiliary Settings/overlay HWNDs).
    pub ignored_windows: Vec<WindowId>,
    /// User-configurable process basenames (case-insensitive, e.g., `"wallpaper32.exe"`)
    /// exempted from triggering Fullscreen Auto-Pause.
    pub whitelisted_processes: Vec<String>,
    /// User-configurable window class names (case-insensitive) exempted from
    /// triggering Fullscreen Auto-Pause.
    pub whitelisted_classes: Vec<String>,
    /// Pixel tolerance when comparing `DWMWA_EXTENDED_FRAME_BOUNDS` against
    /// `MonitorInfo::bounds_px` (handles ±1 px rounding on fractional DPI scales).
    pub edge_tolerance_px: i32,
    /// Pixel tolerance when checking whether an edge-snapped window touches a
    /// monitor edge for Breeze Auto De-Float.
    pub breeze_edge_touch_tolerance_px: i32,
}

impl FullscreenEvaluationConfig {
    /// Creates a default configuration for `self_process_id`.
    #[must_use]
    pub const fn new(self_process_id: u32) -> Self {
        Self {
            self_process_id,
            ignored_windows: Vec::new(),
            whitelisted_processes: Vec::new(),
            whitelisted_classes: Vec::new(),
            edge_tolerance_px: 1,
            breeze_edge_touch_tolerance_px: 2,
        }
    }

    /// Creates a default configuration using the current OS process ID.
    #[must_use]
    pub fn for_current_process() -> Self {
        Self::new(std::process::id())
    }

    /// Adds an explicit window ID to ignore.
    #[must_use]
    pub fn with_ignored_window(mut self, hwnd: WindowId) -> Self {
        self.ignored_windows.push(hwnd);
        self
    }

    /// Adds a case-insensitive process executable basename (e.g., `"obs64.exe"`)
    /// to the fullscreen auto-pause whitelist.
    #[must_use]
    pub fn with_whitelisted_process(mut self, exe_name: impl Into<String>) -> Self {
        let trimmed = exe_name.into().trim().to_owned();
        if !trimmed.is_empty() {
            self.whitelisted_processes.push(trimmed);
        }
        self
    }

    /// Adds a case-insensitive Win32 window class name to the fullscreen
    /// auto-pause whitelist.
    #[must_use]
    pub fn with_whitelisted_class(mut self, class_name: impl Into<String>) -> Self {
        let trimmed = class_name.into().trim().to_owned();
        if !trimmed.is_empty() {
            self.whitelisted_classes.push(trimmed);
        }
        self
    }

    /// Overrides the geometric edge tolerance in physical pixels (clamped to `0..=16`).
    #[must_use]
    pub const fn with_edge_tolerance_px(mut self, tolerance_px: i32) -> Self {
        self.edge_tolerance_px = if tolerance_px < 0 {
            0
        } else if tolerance_px > 16 {
            16
        } else {
            tolerance_px
        };
        self
    }

    /// Overrides the Breeze edge-snap touch tolerance in physical pixels (clamped to `0..=16`).
    #[must_use]
    pub const fn with_breeze_edge_touch_tolerance_px(mut self, tolerance_px: i32) -> Self {
        self.breeze_edge_touch_tolerance_px = if tolerance_px < 0 {
            0
        } else if tolerance_px > 16 {
            16
        } else {
            tolerance_px
        };
        self
    }

    /// Returns `true` if process basename resolution is needed during live
    /// enumeration (zero `OpenProcess` calls occur when no process whitelist is configured).
    #[must_use]
    pub fn requires_process_name_lookup(&self) -> bool {
        !self.whitelisted_processes.is_empty()
    }
}

/// Resolved fullscreen state for a single physical monitor.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MonitorFullscreenState {
    /// Stable EDID-backed monitor key.
    pub monitor_key: MonitorKey,
    /// `true` when fullscreen auto-pause is active on this monitor.
    pub active: bool,
    /// Signal(s) that produced `active`.
    pub reason: FullscreenReason,
    /// Fullscreen window responsible for triggering the state, when known.
    pub trigger_window: Option<WindowId>,
}

/// Transition event emitted by [`FullscreenTracker::update`] whenever a
/// monitor enters or exits fullscreen auto-pause (`docs/TECHNICAL_DESIGN.md` §5.2).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FullscreenChanged {
    /// Stable EDID-backed monitor key.
    pub monitor_key: MonitorKey,
    /// New active state (`true` = pause timers/animations, `false` = resume).
    pub active: bool,
    /// Signal(s) that produced the new state.
    pub reason: FullscreenReason,
    /// Triggering window ID when `active` is `true`, if known.
    pub trigger_window: Option<WindowId>,
}

/// Complete per-monitor Hybrid Fullscreen evaluation snapshot.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HybridFullscreenReport {
    /// Global Windows Shell `SHQueryUserNotificationState()` reading.
    pub notification_state: UserNotificationState,
    /// Per-monitor fullscreen states in the same deterministic order as `monitors`.
    pub per_monitor: Vec<MonitorFullscreenState>,
}

impl HybridFullscreenReport {
    /// Returns `true` if at least one monitor is currently fullscreen.
    #[must_use]
    pub fn any_active(&self) -> bool {
        self.per_monitor.iter().any(|m| m.active)
    }

    /// Returns `true` if `monitor_key` is currently fullscreen.
    #[must_use]
    pub fn is_monitor_fullscreen(&self, monitor_key: &MonitorKey) -> bool {
        self.state_for(monitor_key).is_some_and(|m| m.active)
    }

    /// Looks up the fullscreen state for a specific monitor.
    #[must_use]
    pub fn state_for(&self, monitor_key: &MonitorKey) -> Option<&MonitorFullscreenState> {
        self.per_monitor
            .iter()
            .find(|m| &m.monitor_key == monitor_key)
    }

    /// Iterates over all monitor keys currently in fullscreen auto-pause.
    pub fn active_monitors(&self) -> impl Iterator<Item = &MonitorKey> {
        self.per_monitor
            .iter()
            .filter(|m| m.active)
            .map(|m| &m.monitor_key)
    }
}

/// Returns `true` if `window` matches an explicit user whitelist entry
/// (process basename or window class name, case-insensitive).
#[must_use]
pub fn is_window_whitelisted(
    window: &ObservedWindowSnapshot,
    cfg: &FullscreenEvaluationConfig,
) -> bool {
    if let Some(proc_name) = window.process_name.as_deref() {
        let trimmed = proc_name.trim();
        if !trimmed.is_empty()
            && cfg
                .whitelisted_processes
                .iter()
                .any(|w| w.eq_ignore_ascii_case(trimmed))
        {
            return true;
        }
    }

    let cls = window.class_name.trim();
    !cls.is_empty()
        && cfg
            .whitelisted_classes
            .iter()
            .any(|w| w.eq_ignore_ascii_case(cls))
}

/// Returns `true` if `window` is an eligible normal application window
/// (visible, non-minimized, non-cloaked, non-tool, non-self, non-shell, and
/// non-empty bounds).
///
/// Note: user fullscreen whitelisting is checked separately via
/// [`is_window_whitelisted`] so Intellihide and Breeze Auto De-Float still
/// respond cleanly to whitelisted apps if desired.
#[must_use]
pub fn is_window_eligible_for_observation(
    window: &ObservedWindowSnapshot,
    cfg: &FullscreenEvaluationConfig,
) -> bool {
    if !window.visible || window.minimized || is_window_cloaked(window.cloaked) {
        return false;
    }
    if window.is_tool_window {
        return false;
    }
    if window.process_id != 0 && window.process_id == cfg.self_process_id {
        return false;
    }
    if cfg.ignored_windows.contains(&window.hwnd) {
        return false;
    }
    if is_ignored_system_class(&window.class_name) {
        return false;
    }
    if window.extended_frame_bounds.is_empty() {
        return false;
    }
    true
}

/// Returns `true` if `window` is eligible to trigger Fullscreen Auto-Pause
/// (passes [`is_window_eligible_for_observation`] and is not whitelisted).
#[must_use]
pub fn is_window_eligible_for_fullscreen(
    window: &ObservedWindowSnapshot,
    cfg: &FullscreenEvaluationConfig,
) -> bool {
    is_window_eligible_for_observation(window, cfg) && !is_window_whitelisted(window, cfg)
}

/// Returns `true` if `window_bounds` covers `monitor_bounds` on all four edges
/// within `tolerance_px` physical pixels.
#[must_use]
pub const fn covers_monitor(
    window_bounds: RectPx,
    monitor_bounds: RectPx,
    tolerance_px: i32,
) -> bool {
    if window_bounds.is_empty() || monitor_bounds.is_empty() {
        return false;
    }
    let tol = if tolerance_px < 0 { 0 } else { tolerance_px };
    window_bounds.left <= monitor_bounds.left.saturating_add(tol)
        && window_bounds.top <= monitor_bounds.top.saturating_add(tol)
        && window_bounds.right >= monitor_bounds.right.saturating_sub(tol)
        && window_bounds.bottom >= monitor_bounds.bottom.saturating_sub(tol)
}

/// Evaluates **Hybrid Per-Monitor Fullscreen Auto-Pause** (`TECHNICAL_DESIGN.md`
/// §5.2 & `RESEARCH.md` Topic 35) from a monitor topology snapshot, visible
/// top-level windows, and `SHQueryUserNotificationState()`.
#[must_use]
pub fn evaluate_hybrid_fullscreen(
    monitors: &[MonitorInfo],
    windows: &[ObservedWindowSnapshot],
    notification_state: UserNotificationState,
    cfg: &FullscreenEvaluationConfig,
) -> HybridFullscreenReport {
    let foreground = windows.iter().find(|w| w.is_foreground);

    // Determine which monitor (if any) receives the global `SHQueryUserNotificationState`
    // fullscreen attribution so a fullscreen game on Monitor 2 does not freeze
    // Monitor 1's Dock.
    let quns_target_monitor: Option<(MonitorKey, Option<WindowId>)> =
        if notification_state.is_fullscreen_signal() {
            resolve_quns_target_monitor(monitors, foreground, notification_state, cfg)
        } else {
            None
        };

    let mut per_monitor = Vec::with_capacity(monitors.len());

    for monitor in monitors {
        // Prefer foreground geometric fullscreen trigger if multiple stacked
        // borderless windows cover the same monitor.
        let geo_trigger = windows
            .iter()
            .filter(|w| {
                is_window_eligible_for_fullscreen(w, cfg)
                    && covers_monitor(
                        w.extended_frame_bounds,
                        monitor.bounds_px,
                        cfg.edge_tolerance_px,
                    )
            })
            .max_by_key(|w| w.is_foreground)
            .map(|w| w.hwnd);

        let (quns_active, quns_trigger) = match &quns_target_monitor {
            Some((target_key, hwnd)) if target_key == &monitor.key => (true, *hwnd),
            _ => (false, None),
        };

        let reason = FullscreenReason::combine(geo_trigger.is_some(), quns_active);
        let trigger_window = geo_trigger.or(quns_trigger);

        per_monitor.push(MonitorFullscreenState {
            monitor_key: monitor.key.clone(),
            active: reason.is_active(),
            reason,
            trigger_window,
        });
    }

    HybridFullscreenReport {
        notification_state,
        per_monitor,
    }
}

fn resolve_quns_target_monitor(
    monitors: &[MonitorInfo],
    foreground: Option<&ObservedWindowSnapshot>,
    notification_state: UserNotificationState,
    cfg: &FullscreenEvaluationConfig,
) -> Option<(MonitorKey, Option<WindowId>)> {
    if let Some(fg) = foreground {
        // Honor explicit user whitelist even if `SHQueryUserNotificationState`
        // reports `QUNS_BUSY` / `QUNS_RUNNING_D3D_FULL_SCREEN` for that app.
        if is_window_whitelisted(fg, cfg) {
            return None;
        }

        if is_window_eligible_for_observation(fg, cfg) {
            let mon_key = fg
                .monitor_key
                .as_ref()
                .filter(|k| monitors.iter().any(|m| &m.key == *k))
                .cloned()
                .or_else(|| resolve_monitor_key_for_rect(monitors, fg.extended_frame_bounds));

            if let Some(key) = mon_key {
                return Some((key, Some(fg.hwnd)));
            }
        } else if !notification_state.is_exclusive_d3d_or_presentation() {
            // Avoid false `QUNS_BUSY` pauses when focus is on an ignored
            // desktop/shell window (`Progman`, `WorkerW`, `Shell_TrayWnd`) or self.
            return None;
        }
    }

    // For exclusive D3D fullscreen or Windows Presentation Mode when no
    // foreground HWND maps cleanly to a monitor, fall back to the primary monitor.
    if notification_state.is_exclusive_d3d_or_presentation() {
        let primary = monitors
            .iter()
            .find(|m| m.is_primary)
            .or_else(|| monitors.first());
        return primary.map(|m| (m.key.clone(), foreground.map(|fg| fg.hwnd)));
    }

    None
}

/// Resolves the best-matching [`MonitorKey`] for a window rectangle by maximum
/// intersection area (or nearest monitor center fallback).
#[must_use]
pub fn resolve_monitor_key_for_rect(monitors: &[MonitorInfo], rect: RectPx) -> Option<MonitorKey> {
    if monitors.is_empty() || rect.is_empty() {
        return None;
    }

    let mut best_overlap: Option<(&MonitorInfo, i64)> = None;
    for monitor in monitors {
        let overlap_w = i64::from(
            rect.right.min(monitor.bounds_px.right) - rect.left.max(monitor.bounds_px.left),
        );
        let overlap_h = i64::from(
            rect.bottom.min(monitor.bounds_px.bottom) - rect.top.max(monitor.bounds_px.top),
        );
        if overlap_w > 0 && overlap_h > 0 {
            let area = overlap_w.saturating_mul(overlap_h);
            if best_overlap.is_none_or(|(_, best_area)| area > best_area) {
                best_overlap = Some((monitor, area));
            }
        }
    }

    if let Some((monitor, _)) = best_overlap {
        return Some(monitor.key.clone());
    }

    // Fallback: nearest monitor center.
    let cx = i64::from(rect.left) + i64::from(rect.width()) / 2;
    let cy = i64::from(rect.top) + i64::from(rect.height()) / 2;
    monitors
        .iter()
        .min_by_key(|m| {
            let mx = i64::from(m.bounds_px.left) + i64::from(m.bounds_px.width()) / 2;
            let my = i64::from(m.bounds_px.top) + i64::from(m.bounds_px.height()) / 2;
            let dx = cx - mx;
            let dy = cy - my;
            dx.saturating_mul(dx).saturating_add(dy.saturating_mul(dy))
        })
        .map(|m| m.key.clone())
}

/// Stateful per-monitor transition tracker emitting [`FullscreenChanged`] only
/// when a monitor enters or leaves fullscreen auto-pause.
#[derive(Debug, Default, Clone)]
pub struct FullscreenTracker {
    states: BTreeMap<MonitorKey, MonitorFullscreenState>,
}

impl FullscreenTracker {
    /// Creates an empty tracker with no fullscreen monitors.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            states: BTreeMap::new(),
        }
    }

    /// Reconciles `report` against previously tracked states and returns only
    /// monitors whose `active` state transitioned (including unplugged monitors
    /// that were previously active).
    pub fn update(&mut self, report: &HybridFullscreenReport) -> Vec<FullscreenChanged> {
        let mut transitions = Vec::new();
        let mut seen_keys = Vec::with_capacity(report.per_monitor.len());

        for next in &report.per_monitor {
            seen_keys.push(next.monitor_key.clone());
            let prev_active = self.states.get(&next.monitor_key).is_some_and(|s| s.active);

            if prev_active != next.active {
                transitions.push(FullscreenChanged {
                    monitor_key: next.monitor_key.clone(),
                    active: next.active,
                    reason: next.reason,
                    trigger_window: next.trigger_window,
                });
            }
            self.states.insert(next.monitor_key.clone(), next.clone());
        }

        // Remove disconnected monitors, emitting `active = false` if they were
        // previously paused so downstream consumers resume cleanly.
        let stale_keys: Vec<MonitorKey> = self
            .states
            .keys()
            .filter(|k| !seen_keys.contains(k))
            .cloned()
            .collect();
        for stale in stale_keys {
            if let Some(prev) = self.states.remove(&stale)
                && prev.active
            {
                transitions.push(FullscreenChanged {
                    monitor_key: stale,
                    active: false,
                    reason: FullscreenReason::None,
                    trigger_window: None,
                });
            }
        }

        transitions
    }

    /// Returns `true` if any tracked monitor is currently fullscreen.
    #[must_use]
    pub fn any_fullscreen(&self) -> bool {
        self.states.values().any(|s| s.active)
    }

    /// Returns `true` if `monitor_key` is currently fullscreen.
    #[must_use]
    pub fn is_monitor_fullscreen(&self, monitor_key: &MonitorKey) -> bool {
        self.states.get(monitor_key).is_some_and(|s| s.active)
    }

    /// Returns the last tracked state for `monitor_key`.
    #[must_use]
    pub fn state_for(&self, monitor_key: &MonitorKey) -> Option<&MonitorFullscreenState> {
        self.states.get(monitor_key)
    }

    /// Iterates over all monitor keys currently in fullscreen auto-pause.
    pub fn active_monitors(&self) -> impl Iterator<Item = &MonitorKey> {
        self.states.iter().filter(|(_, s)| s.active).map(|(k, _)| k)
    }
}

/// Shared consumer #2 (`TECHNICAL_DESIGN.md` §5.2): checks whether any eligible
/// visible, non-cloaked window intersects a Dock's active physical bounds on
/// `monitor_key` (driving **Dock Intellihide**).
#[must_use]
pub fn has_intellihide_overlap(
    windows: &[ObservedWindowSnapshot],
    dock_rect_px: RectPx,
    monitor_key: &MonitorKey,
    cfg: &FullscreenEvaluationConfig,
) -> bool {
    if dock_rect_px.is_empty() {
        return false;
    }

    windows.iter().any(|w| {
        if !is_window_eligible_for_observation(w, cfg) {
            return false;
        }
        if let Some(win_mon) = w.monitor_key.as_ref()
            && win_mon != monitor_key
            && !rects_intersect_px(w.extended_frame_bounds, dock_rect_px)
        {
            return false;
        }
        rects_intersect_px(w.extended_frame_bounds, dock_rect_px)
    })
}

/// Shared consumer #3 (`TECHNICAL_DESIGN.md` §5.2): checks whether any eligible
/// maximized (`IsZoomed`) or edge-snapped window touches `dock_edge` on
/// `monitor` (driving **Breeze Auto De-Float** between `floating` and `defloated`).
#[must_use]
pub fn should_breeze_defloat(
    windows: &[ObservedWindowSnapshot],
    monitor: &MonitorInfo,
    dock_edge: ScreenEdge,
    cfg: &FullscreenEvaluationConfig,
) -> bool {
    let tol = cfg.breeze_edge_touch_tolerance_px.max(0);
    let work = monitor.work_area_px;
    let full = monitor.bounds_px;

    windows.iter().any(|w| {
        if !is_window_eligible_for_observation(w, cfg) {
            return false;
        }

        let on_monitor = w.monitor_key.as_ref().map_or_else(
            || rects_intersect_px(w.extended_frame_bounds, full),
            |k| k == &monitor.key,
        );
        if !on_monitor {
            return false;
        }

        if w.maximized {
            return true;
        }

        window_touches_edge(w.extended_frame_bounds, work, full, dock_edge, tol)
    })
}

const fn rects_intersect_px(a: RectPx, b: RectPx) -> bool {
    !a.is_empty()
        && !b.is_empty()
        && a.left < b.right
        && a.right > b.left
        && a.top < b.bottom
        && a.bottom > b.top
}

const fn window_touches_edge(
    bounds: RectPx,
    work_area: RectPx,
    monitor_bounds: RectPx,
    edge: ScreenEdge,
    tolerance_px: i32,
) -> bool {
    if bounds.is_empty() || work_area.is_empty() {
        return false;
    }
    match edge {
        ScreenEdge::Bottom => {
            bounds.bottom >= work_area.bottom.saturating_sub(tolerance_px)
                && bounds.bottom <= monitor_bounds.bottom.saturating_add(tolerance_px)
        }
        ScreenEdge::Top => {
            bounds.top <= work_area.top.saturating_add(tolerance_px)
                && bounds.top >= monitor_bounds.top.saturating_sub(tolerance_px)
        }
        ScreenEdge::Left => {
            bounds.left <= work_area.left.saturating_add(tolerance_px)
                && bounds.left >= monitor_bounds.left.saturating_sub(tolerance_px)
        }
        ScreenEdge::Right => {
            bounds.right >= work_area.right.saturating_sub(tolerance_px)
                && bounds.right <= monitor_bounds.right.saturating_add(tolerance_px)
        }
    }
}

#[cfg(windows)]
mod win {
    use core::ffi::c_void;
    use core::mem::size_of;
    use core::ptr::null_mut;

    use ijad_core::{MonitorInfo, RectPx, WindowId};

    use crate::bindings::{
        BOOL, DWMWA_CLOAKED, DWMWA_EXTENDED_FRAME_BOUNDS, DwmGetWindowAttribute, EnumWindows,
        GWL_EXSTYLE, GetClassNameW, GetForegroundWindow, GetWindowLongW, GetWindowRect,
        GetWindowThreadProcessId, HWND, IsIconic, IsWindowVisible, IsZoomed, LPARAM,
        MONITOR_DEFAULTTONEAREST, MonitorFromWindow, OpenProcess,
        PROCESS_QUERY_LIMITED_INFORMATION, QUERY_USER_NOTIFICATION_STATE,
        QueryFullProcessImageNameW, RECT, SHQueryUserNotificationState, WS_EX_APPWINDOW,
        WS_EX_TOOLWINDOW,
    };
    use crate::error::{Win32Error, Win32Result};
    use crate::raii::{OwnedHandle, catch_ffi_panic};
    use crate::wide::from_wide_null_terminated;

    use super::{
        FullscreenEvaluationConfig, HybridFullscreenReport, ObservedWindowSnapshot,
        UserNotificationState, evaluate_hybrid_fullscreen, resolve_monitor_key_for_rect,
    };

    /// Queries Windows Shell's current `QUERY_USER_NOTIFICATION_STATE` via
    /// `SHQueryUserNotificationState`.
    pub fn query_user_notification_state() -> Win32Result<UserNotificationState> {
        let mut raw: QUERY_USER_NOTIFICATION_STATE = 0;
        // SAFETY: `raw` is a valid writable `QUERY_USER_NOTIFICATION_STATE` out-parameter.
        let hr = unsafe { SHQueryUserNotificationState(&mut raw) };
        if hr < 0 {
            return Err(Win32Error::from_hresult("SHQueryUserNotificationState", hr));
        }
        Ok(UserNotificationState::from_raw(raw))
    }

    /// Queries a window's visible extended frame bounds via
    /// `DwmGetWindowAttribute(hwnd, DWMWA_EXTENDED_FRAME_BOUNDS, ...)`, falling
    /// back cleanly to `GetWindowRect` if DWM returns an error.
    pub fn query_window_extended_bounds(window: WindowId) -> Win32Result<RectPx> {
        let hwnd = window.0 as usize as HWND;
        if hwnd.is_null() {
            return Err(Win32Error::InvalidParameter {
                name: "window",
                reason: "window handle must not be null".to_owned(),
            });
        }

        let mut rect = RECT::default();
        // SAFETY: `rect` is a valid writable `RECT` matching `size_of::<RECT>()`.
        let hr = unsafe {
            DwmGetWindowAttribute(
                hwnd,
                DWMWA_EXTENDED_FRAME_BOUNDS as u32,
                (&mut rect as *mut RECT).cast::<c_void>(),
                size_of::<RECT>() as u32,
            )
        };
        if hr >= 0 {
            return Ok(RectPx::new(rect.left, rect.top, rect.right, rect.bottom));
        }

        // SAFETY: `rect` is a valid writable `RECT` out-parameter.
        let ok = unsafe { GetWindowRect(hwnd, &mut rect) };
        if ok == 0 {
            return Err(Win32Error::last_os_error("GetWindowRect"));
        }
        Ok(RectPx::new(rect.left, rect.top, rect.right, rect.bottom))
    }

    /// Queries the `DWMWA_CLOAKED` bitmask for `window` (`0` if uncloaked or if
    /// DWM does not track the window).
    #[must_use]
    pub fn query_window_cloaked(window: WindowId) -> u32 {
        let hwnd = window.0 as usize as HWND;
        if hwnd.is_null() {
            return 0;
        }
        let mut cloaked: u32 = 0;
        // SAFETY: `cloaked` is a valid writable `u32` matching `size_of::<u32>()`.
        let hr = unsafe {
            DwmGetWindowAttribute(
                hwnd,
                DWMWA_CLOAKED as u32,
                (&mut cloaked as *mut u32).cast::<c_void>(),
                size_of::<u32>() as u32,
            )
        };
        if hr >= 0 { cloaked } else { 0 }
    }

    /// Reads the Win32 window class name via `GetClassNameW`.
    #[must_use]
    pub fn query_window_class_name(window: WindowId) -> String {
        let hwnd = window.0 as usize as HWND;
        if hwnd.is_null() {
            return String::new();
        }
        let mut buf = [0u16; 256];
        // SAFETY: `buf` is a writable UTF-16 buffer of length `buf.len() as i32`.
        let len = unsafe { GetClassNameW(hwnd, buf.as_mut_ptr(), buf.len() as i32) };
        if len <= 0 {
            return String::new();
        }
        let slice = &buf[..(len as usize).min(buf.len())];
        from_wide_null_terminated(slice)
    }

    /// Queries the executable basename (e.g., `"notepad.exe"`) for `pid` using
    /// strictly minimal `PROCESS_QUERY_LIMITED_INFORMATION` (`AGENTS.md` §4.3)
    /// and deterministic [`OwnedHandle`] RAII cleanup.
    #[must_use]
    pub fn query_process_basename_limited(pid: u32) -> Option<String> {
        if pid == 0 {
            return None;
        }
        // SAFETY: Opens external process strictly with `PROCESS_QUERY_LIMITED_INFORMATION`
        // and non-inheritable handle; wrapped immediately in `OwnedHandle`.
        let raw = unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION as u32, 0, pid) };
        // SAFETY: `raw` was returned by `OpenProcess` and is owned solely by us.
        let handle = unsafe { OwnedHandle::from_raw(raw) }?;

        let mut buf = [0u16; 512];
        let mut len = buf.len() as u32;
        // SAFETY: `handle` is valid with `PROCESS_QUERY_LIMITED_INFORMATION`,
        // `dwFlags = 0` (`PROCESS_NAME_WIN32`), and `buf` has capacity `len`.
        let ok =
            unsafe { QueryFullProcessImageNameW(handle.as_raw(), 0, buf.as_mut_ptr(), &mut len) };
        if ok == 0 || len == 0 {
            return None;
        }

        let full_path = from_wide_null_terminated(&buf[..(len as usize).min(buf.len())]);
        full_path
            .rsplit(['\\', '/'])
            .next()
            .filter(|s| !s.is_empty())
            .map(ToOwned::to_owned)
    }

    /// Captures an [`ObservedWindowSnapshot`] for a single top-level [`WindowId`].
    ///
    /// Returns `None` if `window` is null or its bounds cannot be queried.
    #[must_use]
    pub fn snapshot_window(
        window: WindowId,
        foreground: Option<WindowId>,
        monitors: &[MonitorInfo],
        query_process_names: bool,
    ) -> Option<ObservedWindowSnapshot> {
        let hwnd = window.0 as usize as HWND;
        if hwnd.is_null() {
            return None;
        }

        // SAFETY: `IsWindowVisible`, `IsIconic`, `IsZoomed`, and `GetWindowLongW`
        // safely accept any `HWND` (returning 0 on destroyed handles).
        let visible = unsafe { IsWindowVisible(hwnd) } != 0;
        // SAFETY: Querying iconic state on an existing HWND is side-effect free.
        let minimized = unsafe { IsIconic(hwnd) } != 0;
        // SAFETY: Querying maximized state on an existing HWND is side-effect free.
        let maximized = unsafe { IsZoomed(hwnd) } != 0;

        let mut process_id: u32 = 0;
        // SAFETY: `process_id` is a valid writable `u32` pointer.
        let _ = unsafe { GetWindowThreadProcessId(hwnd, &mut process_id) };

        let cloaked = query_window_cloaked(window);
        let bounds = query_window_extended_bounds(window).ok()?;

        // SAFETY: `GWL_EXSTYLE` reads extended window style bits without mutation.
        let ex_style = unsafe { GetWindowLongW(hwnd, GWL_EXSTYLE) } as u32;
        let is_tool_window = (ex_style & (WS_EX_TOOLWINDOW as u32)) != 0
            && (ex_style & (WS_EX_APPWINDOW as u32)) == 0;

        let class_name = query_window_class_name(window);
        let process_name = if query_process_names && visible && !minimized && cloaked == 0 {
            query_process_basename_limited(process_id)
        } else {
            None
        };

        // Ensure monitor lookup is anchored even if the window is partially off-screen.
        // SAFETY: `MonitorFromWindow` does not allocate a closeable handle.
        let _hmon = unsafe { MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST as u32) };
        let monitor_key = resolve_monitor_key_for_rect(monitors, bounds);

        Some(ObservedWindowSnapshot {
            hwnd: window,
            process_id,
            class_name,
            process_name,
            visible,
            minimized,
            maximized,
            cloaked,
            is_tool_window,
            extended_frame_bounds: bounds,
            monitor_key,
            is_foreground: foreground == Some(window),
        })
    }

    struct EnumWindowsContext<'a> {
        foreground: Option<WindowId>,
        monitors: &'a [MonitorInfo],
        query_process_names: bool,
        snapshots: Vec<ObservedWindowSnapshot>,
    }

    /// Enumerates visible, non-minimized top-level windows on the desktop for
    /// shared fullscreen, Intellihide, and Breeze Auto De-Float evaluation.
    pub fn enumerate_visible_top_level_windows(
        monitors: &[MonitorInfo],
        query_process_names: bool,
    ) -> Win32Result<Vec<ObservedWindowSnapshot>> {
        let foreground = current_foreground_window();

        let mut ctx = EnumWindowsContext {
            foreground,
            monitors,
            query_process_names,
            snapshots: Vec::with_capacity(32),
        };

        // SAFETY: `enum_windows_proc` wraps its body in `catch_ffi_panic` and
        // borrows `ctx` strictly for the synchronous duration of `EnumWindows`.
        let ok = unsafe {
            EnumWindows(
                Some(enum_windows_proc),
                (&mut ctx as *mut EnumWindowsContext<'_>) as LPARAM,
            )
        };
        if ok == 0 {
            return Err(Win32Error::last_os_error("EnumWindows"));
        }

        // Guarantee foreground window is present if it is visible/trackable
        // even in edge cases where Z-order shifted mid-enumeration.
        if let Some(fg_id) = foreground
            && !ctx.snapshots.iter().any(|w| w.hwnd == fg_id)
            && let Some(fg_snap) = snapshot_window(fg_id, foreground, monitors, query_process_names)
        {
            ctx.snapshots.push(fg_snap);
        }

        Ok(ctx.snapshots)
    }

    unsafe extern "system" fn enum_windows_proc(hwnd: HWND, lparam: LPARAM) -> BOOL {
        catch_ffi_panic(0, || {
            if lparam == 0 || hwnd.is_null() {
                return 1;
            }
            // SAFETY: `IsWindowVisible` is side-effect free and skips hidden
            // background windows before doing any allocations or DWM queries.
            if unsafe { IsWindowVisible(hwnd) } == 0 {
                return 1;
            }
            // SAFETY: `lparam` points to the stack-local `EnumWindowsContext`
            // alive for the entire synchronous `EnumWindows` invocation.
            let ctx = unsafe { &mut *(lparam as *mut EnumWindowsContext<'_>) };
            let window = WindowId(hwnd as usize as u64);
            if let Some(snap) = snapshot_window(
                window,
                ctx.foreground,
                ctx.monitors,
                ctx.query_process_names,
            ) {
                ctx.snapshots.push(snap);
            }
            1
        })
    }

    /// Performs a single live **Hybrid Per-Monitor Fullscreen Auto-Pause**
    /// evaluation combining `SHQueryUserNotificationState()` and visible
    /// top-level window geometry against `monitors`.
    pub fn evaluate_live_fullscreen(
        monitors: &[MonitorInfo],
        cfg: &FullscreenEvaluationConfig,
    ) -> Win32Result<HybridFullscreenReport> {
        let quns =
            query_user_notification_state().unwrap_or(UserNotificationState::AcceptsNotifications);
        let windows =
            enumerate_visible_top_level_windows(monitors, cfg.requires_process_name_lookup())?;
        Ok(evaluate_hybrid_fullscreen(monitors, &windows, quns, cfg))
    }

    /// Returns the current foreground `HWND` as an opaque [`WindowId`], if any.
    #[must_use]
    pub fn current_foreground_window() -> Option<WindowId> {
        // SAFETY: `GetForegroundWindow` has no preconditions.
        let hwnd = unsafe { GetForegroundWindow() };
        if hwnd.is_null() {
            None
        } else {
            Some(WindowId(hwnd as usize as u64))
        }
    }

    /// Pumps all currently queued Win32 messages on the calling thread via
    /// non-blocking `PeekMessageW(..., PM_REMOVE)` so `WINEVENT_OUTOFCONTEXT`
    /// hooks and `HiddenMessageWindow` notifications dispatch promptly.
    ///
    /// Returns the number of dispatched messages.
    pub fn pump_pending_thread_messages() -> usize {
        use crate::bindings::{DispatchMessageW, MSG, PM_REMOVE, PeekMessageW, TranslateMessage};

        let mut count = 0usize;
        let mut msg = MSG::default();
        loop {
            // SAFETY: `msg` is a valid writable `MSG` struct; `null_mut()` pumps
            // all messages queued for the calling thread non-blockingly.
            let has_msg = unsafe { PeekMessageW(&mut msg, null_mut(), 0, 0, PM_REMOVE as u32) };
            if has_msg == 0 {
                break;
            }
            // SAFETY: `msg` was just populated by `PeekMessageW`.
            unsafe {
                let _ = TranslateMessage(&msg);
                let _ = DispatchMessageW(&msg);
            }
            count += 1;
        }
        count
    }
}

#[cfg(windows)]
pub use win::{
    current_foreground_window, enumerate_visible_top_level_windows, evaluate_live_fullscreen,
    pump_pending_thread_messages, query_process_basename_limited, query_user_notification_state,
    query_window_class_name, query_window_cloaked, query_window_extended_bounds, snapshot_window,
};
