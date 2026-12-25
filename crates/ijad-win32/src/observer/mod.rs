//! Shared event-driven window observer (`SetWinEventHook`) and Hybrid
//! Per-Monitor Fullscreen Auto-Pause, Intellihide, and Breeze Auto De-Float
//! detection (`P0-07`, `docs/TECHNICAL_DESIGN.md` §5.2).

pub mod fullscreen;
pub mod win_event;

pub use fullscreen::{
    DEFAULT_IGNORED_WINDOW_CLASSES, DESKTOP_SHELL_CLASSES, DWM_CLOAKED_APP_BIT,
    DWM_CLOAKED_INHERITED_BIT, DWM_CLOAKED_SHELL_BIT, FullscreenChanged,
    FullscreenEvaluationConfig, FullscreenReason, FullscreenTracker, HybridFullscreenReport,
    MonitorFullscreenState, ObservedWindowSnapshot, UserNotificationState, covers_monitor,
    evaluate_hybrid_fullscreen, has_intellihide_overlap, is_desktop_shell_class,
    is_ignored_system_class, is_window_cloaked, is_window_eligible_for_fullscreen,
    is_window_eligible_for_observation, is_window_whitelisted, resolve_monitor_key_for_rect,
    should_breeze_defloat,
};
#[cfg(windows)]
pub use fullscreen::{
    current_foreground_window, enumerate_visible_top_level_windows, evaluate_live_fullscreen,
    pump_pending_thread_messages, query_process_basename_limited, query_user_notification_state,
    query_window_class_name, query_window_cloaked, query_window_extended_bounds, snapshot_window,
};
#[cfg(windows)]
pub use win_event::{OwnedWinEventHook, WindowEventObserver, active_thread_win_event_hook_count};
pub use win_event::{
    WIN32_CHILDID_SELF, WIN32_EVENT_OBJECT_CREATE, WIN32_EVENT_OBJECT_DESTROY,
    WIN32_EVENT_OBJECT_HIDE, WIN32_EVENT_OBJECT_LOCATIONCHANGE, WIN32_EVENT_OBJECT_SHOW,
    WIN32_EVENT_SYSTEM_FOREGROUND, WIN32_EVENT_SYSTEM_MINIMIZEEND,
    WIN32_EVENT_SYSTEM_MINIMIZESTART, WIN32_EVENT_SYSTEM_MOVESIZEEND, WIN32_OBJID_WINDOW,
    WIN32_WINEVENT_OUTOFCONTEXT, WIN32_WINEVENT_SKIPOWNPROCESS, WinEventObserverConfig,
    WinEventRange, WindowEvent, WindowEventKind, should_dispatch_window_event,
};
