//! Shared event-driven `SetWinEventHook` window observer (`AGENTS.md` §4.2 &
//! `docs/TECHNICAL_DESIGN.md` §5.2).
//!
//! Uses exclusively out-of-context (`WINEVENT_OUTOFCONTEXT`) accessibility
//! window event hooks with zero DLL injection and zero low-level input hooks
//! (`WH_MOUSE_LL` / `WH_KEYBOARD_LL`).
//!
//! A single [`WindowEventObserver`] instance on the Core Runner's STA thread
//! feeds all consumers (Hybrid Fullscreen Auto-Pause, Dock Intellihide,
//! Breeze Auto De-Float, `Win + D` Z-order controller, and optional running-app
//! lifecycle tracking) without duplicate OS hooks or polling loops.

use ijad_core::WindowId;

/// Win32 `EVENT_SYSTEM_FOREGROUND` (`0x0003`).
pub const WIN32_EVENT_SYSTEM_FOREGROUND: u32 = 0x0003;
/// Win32 `EVENT_SYSTEM_MOVESIZEEND` (`0x000B`).
pub const WIN32_EVENT_SYSTEM_MOVESIZEEND: u32 = 0x000B;
/// Win32 `EVENT_SYSTEM_MINIMIZESTART` (`0x0016`).
pub const WIN32_EVENT_SYSTEM_MINIMIZESTART: u32 = 0x0016;
/// Win32 `EVENT_SYSTEM_MINIMIZEEND` (`0x0017`).
pub const WIN32_EVENT_SYSTEM_MINIMIZEEND: u32 = 0x0017;
/// Win32 `EVENT_OBJECT_CREATE` (`0x8000`).
pub const WIN32_EVENT_OBJECT_CREATE: u32 = 0x8000;
/// Win32 `EVENT_OBJECT_DESTROY` (`0x8001`).
pub const WIN32_EVENT_OBJECT_DESTROY: u32 = 0x8001;
/// Win32 `EVENT_OBJECT_SHOW` (`0x8002`).
pub const WIN32_EVENT_OBJECT_SHOW: u32 = 0x8002;
/// Win32 `EVENT_OBJECT_HIDE` (`0x8003`).
pub const WIN32_EVENT_OBJECT_HIDE: u32 = 0x8003;
/// Win32 `EVENT_OBJECT_LOCATIONCHANGE` (`0x800B`).
pub const WIN32_EVENT_OBJECT_LOCATIONCHANGE: u32 = 0x800B;

/// Win32 `OBJID_WINDOW` (`0`).
pub const WIN32_OBJID_WINDOW: i32 = 0;
/// Win32 `CHILDID_SELF` (`0`).
pub const WIN32_CHILDID_SELF: i32 = 0;

/// Win32 `WINEVENT_OUTOFCONTEXT` (`0x0000`) — guarantees zero DLL injection.
pub const WIN32_WINEVENT_OUTOFCONTEXT: u32 = 0x0000;
/// Win32 `WINEVENT_SKIPOWNPROCESS` (`0x0002`) — ignores events emitted by self.
pub const WIN32_WINEVENT_SKIPOWNPROCESS: u32 = 0x0002;

/// Inclusive Win32 `SetWinEventHook(eventMin, eventMax, ...)` range.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct WinEventRange {
    /// Minimum event constant (inclusive).
    pub event_min: u32,
    /// Maximum event constant (inclusive).
    pub event_max: u32,
}

impl WinEventRange {
    /// Creates an inclusive `[event_min, event_max]` range.
    #[must_use]
    pub const fn new(event_min: u32, event_max: u32) -> Self {
        Self {
            event_min,
            event_max,
        }
    }

    /// Creates a single-event range `[event, event]`.
    #[must_use]
    pub const fn single(event: u32) -> Self {
        Self {
            event_min: event,
            event_max: event,
        }
    }
}

/// High-level window event emitted by [`WindowEventObserver`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum WindowEventKind {
    /// Foreground window changed (`EVENT_SYSTEM_FOREGROUND`).
    ForegroundChanged,
    /// User finished moving or resizing a window (`EVENT_SYSTEM_MOVESIZEEND`).
    MoveSizeEnd,
    /// A window is about to be minimized (`EVENT_SYSTEM_MINIMIZESTART`).
    MinimizeStart,
    /// A window is about to be restored from minimized (`EVENT_SYSTEM_MINIMIZEEND`).
    MinimizeEnd,
    /// Top-level window position or size changed (`EVENT_OBJECT_LOCATIONCHANGE`).
    LocationChanged,
    /// Top-level window created (`EVENT_OBJECT_CREATE`).
    ObjectCreated,
    /// Top-level window destroyed (`EVENT_OBJECT_DESTROY`).
    ObjectDestroyed,
    /// Top-level window shown (`EVENT_OBJECT_SHOW`).
    ObjectShown,
    /// Top-level window hidden (`EVENT_OBJECT_HIDE`).
    ObjectHidden,
    /// Any other WinEvent code.
    Other(u32),
}

impl WindowEventKind {
    /// Decodes a raw Win32 `EVENT_*` constant into [`WindowEventKind`].
    #[must_use]
    pub const fn from_raw(event: u32) -> Self {
        match event {
            WIN32_EVENT_SYSTEM_FOREGROUND => Self::ForegroundChanged,
            WIN32_EVENT_SYSTEM_MOVESIZEEND => Self::MoveSizeEnd,
            WIN32_EVENT_SYSTEM_MINIMIZESTART => Self::MinimizeStart,
            WIN32_EVENT_SYSTEM_MINIMIZEEND => Self::MinimizeEnd,
            WIN32_EVENT_OBJECT_LOCATIONCHANGE => Self::LocationChanged,
            WIN32_EVENT_OBJECT_CREATE => Self::ObjectCreated,
            WIN32_EVENT_OBJECT_DESTROY => Self::ObjectDestroyed,
            WIN32_EVENT_OBJECT_SHOW => Self::ObjectShown,
            WIN32_EVENT_OBJECT_HIDE => Self::ObjectHidden,
            other => Self::Other(other),
        }
    }

    /// Returns `true` if this event is `EVENT_OBJECT_LOCATIONCHANGE`.
    #[must_use]
    pub const fn is_location_change(self) -> bool {
        matches!(self, Self::LocationChanged)
    }

    /// Returns `true` if this event can affect Fullscreen Auto-Pause,
    /// Dock Intellihide, or Breeze Auto De-Float layout state.
    #[must_use]
    pub const fn affects_layout_or_fullscreen(self) -> bool {
        matches!(
            self,
            Self::ForegroundChanged
                | Self::MoveSizeEnd
                | Self::MinimizeStart
                | Self::MinimizeEnd
                | Self::LocationChanged
                | Self::ObjectDestroyed
                | Self::ObjectShown
                | Self::ObjectHidden
        )
    }
}

/// Structured notification delivered by the shared `SetWinEventHook` observer.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct WindowEvent {
    /// Decoded event kind.
    pub kind: WindowEventKind,
    /// Target top-level `HWND`.
    pub hwnd: WindowId,
    /// Raw Win32 `idObject` (guaranteed `OBJID_WINDOW` for dispatched events).
    pub object_id: i32,
    /// Raw Win32 `idChild` (guaranteed `CHILDID_SELF` for dispatched events).
    pub child_id: i32,
    /// Thread ID that emitted the event.
    pub event_thread_id: u32,
    /// OS tick timestamp (`dwmsEventTime`).
    pub event_time_ms: u32,
}

/// Configuration for [`WindowEventObserver`], selecting minimal targeted
/// `SetWinEventHook` event ranges.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WinEventObserverConfig {
    /// Subscribe to `EVENT_SYSTEM_FOREGROUND`.
    pub watch_foreground: bool,
    /// Subscribe to `EVENT_SYSTEM_MOVESIZEEND`.
    pub watch_move_size_end: bool,
    /// Subscribe to `EVENT_SYSTEM_MINIMIZESTART` and `EVENT_SYSTEM_MINIMIZEEND`.
    pub watch_minimize: bool,
    /// Subscribe to `EVENT_OBJECT_LOCATIONCHANGE`.
    pub watch_location_change: bool,
    /// Subscribe to `EVENT_OBJECT_CREATE..=EVENT_OBJECT_HIDE` (used by `P1-02`
    /// running-indicator tracking).
    pub watch_lifecycle: bool,
    /// Pass `WINEVENT_SKIPOWNPROCESS` so events from our own overlays are skipped
    /// by Windows before reaching our message queue.
    pub skip_own_process: bool,
    /// Scope `EVENT_OBJECT_LOCATIONCHANGE` strictly to the foreground window or
    /// maximized (`IsZoomed`) windows (`docs/TECHNICAL_DESIGN.md` §5.2).
    pub filter_location_to_foreground_or_maximized: bool,
}

impl Default for WinEventObserverConfig {
    fn default() -> Self {
        Self::fullscreen_and_layout()
    }
}

impl WinEventObserverConfig {
    /// Default Phase 0/1/2 profile matching `docs/TECHNICAL_DESIGN.md` §5.2:
    /// `FOREGROUND`, `MOVESIZEEND`, `MINIMIZESTART..=END`, and scoped
    /// `LOCATIONCHANGE` (`WINEVENT_OUTOFCONTEXT | WINEVENT_SKIPOWNPROCESS`).
    #[must_use]
    pub const fn fullscreen_and_layout() -> Self {
        Self {
            watch_foreground: true,
            watch_move_size_end: true,
            watch_minimize: true,
            watch_location_change: true,
            watch_lifecycle: false,
            skip_own_process: true,
            filter_location_to_foreground_or_maximized: true,
        }
    }

    /// Full profile additionally watching top-level `CREATE`/`DESTROY`/`SHOW`/`HIDE`
    /// for event-driven Dock Running Indicator matching (`P1-02`).
    #[must_use]
    pub const fn with_lifecycle_events(mut self, enabled: bool) -> Self {
        self.watch_lifecycle = enabled;
        self
    }

    /// Controls `WINEVENT_SKIPOWNPROCESS` (useful to set `false` in isolated
    /// integration tests observing a test-owned window).
    #[must_use]
    pub const fn with_skip_own_process(mut self, skip: bool) -> Self {
        self.skip_own_process = skip;
        self
    }

    /// Controls whether `EVENT_OBJECT_LOCATIONCHANGE` is restricted to
    /// foreground or maximized windows.
    #[must_use]
    pub const fn with_location_filter(mut self, enabled: bool) -> Self {
        self.filter_location_to_foreground_or_maximized = enabled;
        self
    }

    /// Computes the minimal non-overlapping `SetWinEventHook` `(min, max)`
    /// ranges required by this configuration.
    #[must_use]
    pub fn hook_ranges(&self) -> Vec<WinEventRange> {
        let mut ranges = Vec::with_capacity(5);
        if self.watch_foreground {
            ranges.push(WinEventRange::single(WIN32_EVENT_SYSTEM_FOREGROUND));
        }
        if self.watch_move_size_end {
            ranges.push(WinEventRange::single(WIN32_EVENT_SYSTEM_MOVESIZEEND));
        }
        if self.watch_minimize {
            ranges.push(WinEventRange::new(
                WIN32_EVENT_SYSTEM_MINIMIZESTART,
                WIN32_EVENT_SYSTEM_MINIMIZEEND,
            ));
        }
        if self.watch_lifecycle {
            ranges.push(WinEventRange::new(
                WIN32_EVENT_OBJECT_CREATE,
                WIN32_EVENT_OBJECT_HIDE,
            ));
        }
        if self.watch_location_change {
            ranges.push(WinEventRange::single(WIN32_EVENT_OBJECT_LOCATIONCHANGE));
        }
        ranges
    }

    /// Returns the `dwFlags` bitmask passed to `SetWinEventHook` (always
    /// includes `WINEVENT_OUTOFCONTEXT` — never in-context DLL injection).
    #[must_use]
    pub const fn win32_flags(&self) -> u32 {
        if self.skip_own_process {
            WIN32_WINEVENT_OUTOFCONTEXT | WIN32_WINEVENT_SKIPOWNPROCESS
        } else {
            WIN32_WINEVENT_OUTOFCONTEXT
        }
    }
}

/// Pure-Rust callback pre-filter determining whether a raw `WinEventProc`
/// invocation should be dispatched to observers.
///
/// Rejects null `HWND`s and non-top-level accessibility objects (`idObject !=
/// OBJID_WINDOW` or `idChild != CHILDID_SELF`) in O(1) time so caret, cursor,
/// and child-control location storms never allocate or query DWM.
#[must_use]
pub const fn should_dispatch_window_event(
    hwnd_raw: u64,
    object_id: i32,
    child_id: i32,
    kind: WindowEventKind,
    filter_location_to_foreground_or_maximized: bool,
    is_foreground_or_maximized: bool,
) -> bool {
    if hwnd_raw == 0 || object_id != WIN32_OBJID_WINDOW || child_id != WIN32_CHILDID_SELF {
        return false;
    }
    if matches!(kind, WindowEventKind::LocationChanged)
        && filter_location_to_foreground_or_maximized
        && !is_foreground_or_maximized
    {
        return false;
    }
    true
}

#[cfg(windows)]
mod win {
    use core::cell::RefCell;
    use core::marker::PhantomData;
    use core::ptr::null_mut;
    use std::collections::BTreeMap;
    use std::sync::{Arc, mpsc};

    use ijad_core::WindowId;

    use crate::bindings::{
        CHILDID_SELF, GetCurrentThreadId, GetForegroundWindow, HWINEVENTHOOK, HWND, IsZoomed,
        OBJID_WINDOW, PostMessageW, SetWinEventHook, UnhookWinEvent,
    };
    use crate::error::{Win32Error, Win32Result};
    use crate::raii::catch_ffi_panic;

    use super::{
        WinEventObserverConfig, WinEventRange, WindowEvent, WindowEventKind,
        should_dispatch_window_event,
    };

    type WindowEventCallback = Arc<dyn Fn(WindowEvent) + Send + Sync>;

    struct HookEntry {
        filter_location_to_foreground_or_maximized: bool,
        callback: WindowEventCallback,
    }

    thread_local! {
        // `WINEVENT_OUTOFCONTEXT` hooks are strictly thread-affine: Windows
        // invokes `win_event_proc` only on the STA/UI thread that called
        // `SetWinEventHook`. Storing sinks in a thread-local map keyed by the
        // unique `HWINEVENTHOOK` avoids raw-pointer aliasing and leaks.
        static HOOK_DISPATCH: RefCell<BTreeMap<usize, HookEntry>> = const {
            RefCell::new(BTreeMap::new())
        };
    }

    /// Returns the number of active `SetWinEventHook` dispatch entries registered
    /// on the calling thread (useful for Windows CI attach/detach leak tests).
    #[must_use]
    pub fn active_thread_win_event_hook_count() -> usize {
        HOOK_DISPATCH.with(|map| map.borrow().len())
    }

    /// RAII guard for a single thread-affine Win32 `HWINEVENTHOOK` created via
    /// `SetWinEventHook(WINEVENT_OUTOFCONTEXT, ...)`.
    ///
    /// Automatically removes its thread-local dispatch entry and calls
    /// `UnhookWinEvent` on [`Drop`]. Marked `!Send` and `!Sync` to enforce
    /// Win32 STA/thread affinity at compile time.
    pub struct OwnedWinEventHook {
        raw: HWINEVENTHOOK,
        range: WinEventRange,
        owner_thread_id: u32,
        _not_send_sync: PhantomData<*mut ()>,
    }

    impl core::fmt::Debug for OwnedWinEventHook {
        fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
            f.debug_struct("OwnedWinEventHook")
                .field("raw", &(self.raw as usize))
                .field("range", &self.range)
                .field("owner_thread_id", &self.owner_thread_id)
                .finish()
        }
    }

    impl OwnedWinEventHook {
        /// Installs a single out-of-context WinEvent hook covering `range` on
        /// the calling thread.
        pub fn install(
            range: WinEventRange,
            flags: u32,
            filter_location_to_foreground_or_maximized: bool,
            callback: WindowEventCallback,
        ) -> Win32Result<Self> {
            if range.event_min > range.event_max {
                return Err(Win32Error::InvalidParameter {
                    name: "range",
                    reason: format!(
                        "event_min ({:#X}) must be <= event_max ({:#X})",
                        range.event_min, range.event_max
                    ),
                });
            }

            // SAFETY: `hmodWinEventProc = null` + `WINEVENT_OUTOFCONTEXT` installs
            // an out-of-context hook with zero DLL injection; `win_event_proc`
            // wraps its entire body in `catch_ffi_panic`.
            let raw = unsafe {
                SetWinEventHook(
                    range.event_min,
                    range.event_max,
                    null_mut(),
                    Some(win_event_proc),
                    0,
                    0,
                    flags,
                )
            };
            if raw.is_null() {
                return Err(Win32Error::last_os_error("SetWinEventHook"));
            }

            // SAFETY: `GetCurrentThreadId` has no preconditions.
            let owner_thread_id = unsafe { GetCurrentThreadId() };

            // `WINEVENT_OUTOFCONTEXT` delivers asynchronously via the calling
            // thread's message pump, so inserting immediately after creation is
            // race-free on this thread.
            HOOK_DISPATCH.with(|map| {
                map.borrow_mut().insert(
                    raw as usize,
                    HookEntry {
                        filter_location_to_foreground_or_maximized,
                        callback,
                    },
                );
            });

            Ok(Self {
                raw,
                range,
                owner_thread_id,
                _not_send_sync: PhantomData,
            })
        }

        /// Returns the inclusive event range covered by this hook.
        #[must_use]
        pub const fn range(&self) -> WinEventRange {
            self.range
        }

        /// Returns the Win32 thread ID that owns this hook.
        #[must_use]
        pub const fn owner_thread_id(&self) -> u32 {
            self.owner_thread_id
        }
    }

    impl Drop for OwnedWinEventHook {
        fn drop(&mut self) {
            if !self.raw.is_null() {
                let key = self.raw as usize;
                let _ = HOOK_DISPATCH.try_with(|map| {
                    map.borrow_mut().remove(&key);
                });
                // SAFETY: `self.raw` was returned non-null by `SetWinEventHook`
                // on this thread (`!Send`) and is unhooked exactly once.
                unsafe {
                    let _ = UnhookWinEvent(self.raw);
                }
                self.raw = null_mut();
            }
        }
    }

    unsafe extern "system" fn win_event_proc(
        hwin_event_hook: HWINEVENTHOOK,
        event: u32,
        hwnd: HWND,
        id_object: i32,
        id_child: i32,
        event_thread_id: u32,
        event_time_ms: u32,
    ) {
        catch_ffi_panic((), || {
            // O(1) fast-path rejection before touching TLS or querying Win32.
            if hwnd.is_null() || id_object != OBJID_WINDOW || id_child != CHILDID_SELF {
                return;
            }

            let kind = WindowEventKind::from_raw(event);

            // Clone `Arc` and drop the `RefCell` borrow BEFORE invoking the
            // user callback so re-entrant message pumps or hook drops cannot
            // cause a borrow conflict.
            let entry = HOOK_DISPATCH
                .try_with(|map| {
                    map.borrow().get(&(hwin_event_hook as usize)).map(|e| {
                        (
                            e.filter_location_to_foreground_or_maximized,
                            Arc::clone(&e.callback),
                        )
                    })
                })
                .ok()
                .flatten();

            let Some((filter_location, callback)) = entry else {
                return;
            };

            let is_fg_or_max = if kind.is_location_change() && filter_location {
                // SAFETY: Both `GetForegroundWindow` and `IsZoomed` are
                // read-only Win32 queries safe for any `HWND`.
                unsafe { GetForegroundWindow() == hwnd || IsZoomed(hwnd) != 0 }
            } else {
                true
            };

            let hwnd_u64 = hwnd as usize as u64;
            if !should_dispatch_window_event(
                hwnd_u64,
                id_object,
                id_child,
                kind,
                filter_location,
                is_fg_or_max,
            ) {
                return;
            }

            callback(WindowEvent {
                kind,
                hwnd: WindowId(hwnd_u64),
                object_id: id_object,
                child_id: id_child,
                event_thread_id,
                event_time_ms,
            });
        });
    }

    /// Shared event-driven window observer owning minimal targeted
    /// [`OwnedWinEventHook`] guards on the calling STA/UI thread.
    ///
    /// Dropping [`WindowEventObserver`] deterministically unhooks all
    /// underlying WinEvent hooks and clears thread-local dispatch entries.
    #[derive(Debug)]
    pub struct WindowEventObserver {
        config: WinEventObserverConfig,
        hooks: Vec<OwnedWinEventHook>,
    }

    impl WindowEventObserver {
        /// Installs all configured out-of-context WinEvent hooks, invoking
        /// `on_event` for each matching top-level window event.
        ///
        /// If any hook fails to install, all previously installed hooks are
        /// automatically unhooked on unwind/return via RAII [`Drop`].
        pub fn install<F>(config: WinEventObserverConfig, on_event: F) -> Win32Result<Self>
        where
            F: Fn(WindowEvent) + Send + Sync + 'static,
        {
            let ranges = config.hook_ranges();
            if ranges.is_empty() {
                return Err(Win32Error::InvalidParameter {
                    name: "config",
                    reason: "at least one WinEvent category must be enabled".to_owned(),
                });
            }

            let flags = config.win32_flags();
            let shared_cb: WindowEventCallback = Arc::new(on_event);
            let mut hooks = Vec::with_capacity(ranges.len());

            for range in ranges {
                let hook = OwnedWinEventHook::install(
                    range,
                    flags,
                    config.filter_location_to_foreground_or_maximized,
                    Arc::clone(&shared_cb),
                )?;
                hooks.push(hook);
            }

            Ok(Self { config, hooks })
        }

        /// Installs the observer and returns a paired `mpsc::Receiver<WindowEvent>`.
        pub fn install_channel(
            config: WinEventObserverConfig,
        ) -> Win32Result<(Self, mpsc::Receiver<WindowEvent>)> {
            let (tx, rx) = mpsc::channel();
            let observer = Self::install(config, move |ev| {
                let _ = tx.send(ev);
            })?;
            Ok((observer, rx))
        }

        /// Installs the observer, buffering events into an `mpsc` channel and
        /// posting `wakeup_msg` (`PostMessageW`) to `wakeup_hwnd` so the Core
        /// Runner STA message loop wakes immediately (< 1 ms) without polling.
        pub fn install_with_wakeup(
            config: WinEventObserverConfig,
            wakeup_hwnd: WindowId,
            wakeup_msg: u32,
        ) -> Win32Result<(Self, mpsc::Receiver<WindowEvent>)> {
            let raw_hwnd = wakeup_hwnd.0 as usize;
            if raw_hwnd == 0 {
                return Err(Win32Error::InvalidParameter {
                    name: "wakeup_hwnd",
                    reason: "wakeup window handle must not be null".to_owned(),
                });
            }

            let (tx, rx) = mpsc::channel();
            let observer = Self::install(config, move |ev| {
                if tx.send(ev).is_ok() {
                    // SAFETY: `raw_hwnd` was validated non-null on registration;
                    // `PostMessageW` is asynchronous and returns 0 cleanly if
                    // the window has already been destroyed.
                    unsafe {
                        let _ = PostMessageW(raw_hwnd as HWND, wakeup_msg, 0, 0);
                    }
                }
            })?;
            Ok((observer, rx))
        }

        /// Returns the active [`WinEventObserverConfig`].
        #[must_use]
        pub const fn config(&self) -> &WinEventObserverConfig {
            &self.config
        }

        /// Returns the number of live OS `HWINEVENTHOOK` registrations owned.
        #[must_use]
        pub fn hook_count(&self) -> usize {
            self.hooks.len()
        }
    }
}

#[cfg(windows)]
pub use win::{OwnedWinEventHook, WindowEventObserver, active_thread_win_event_hook_count};
