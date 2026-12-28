//! Event-driven Win32 STA message host (`CoreMessageHost`) and wake-on-demand
//! `GetMessageW` loop for the Core Runner (`P0-09`, `TECHNICAL_DESIGN.md` §3).
//!
//! Guarantees:
//! - Pure Win32 STA blocking via `GetMessageW` (**0.0% idle CPU**, zero Tokio).
//! - Cross-thread wakeups via [`CoreHostWakeHandle`] (`PostMessageW(WM_APP_WAKE)`),
//!   guarded by an atomic alive flag so background MTA threads never post to a
//!   destroyed `HWND`.
//! - Every `WndProc` invocation is wrapped in [`crate::raii::catch_ffi_panic`]
//!   and queues decoded [`CoreHostEvent`]s into a host-owned buffer drained
//!   **outside** `WndProc` (preventing re-entrancy hazards during modal tray
//!   menus or window operations).

use crate::appearance::AppearanceChangeReason;
use crate::appearance::DEFAULT_APPEARANCE_WAKEUP_MESSAGE;
use crate::shell::tray::{DEFAULT_TRAY_CALLBACK_MESSAGE, TrayCallbackEvent};

/// Custom window message (`WM_APP + 1`) delivered by `Shell_NotifyIconW` v4.
pub const WM_APP_TRAY: u32 = DEFAULT_TRAY_CALLBACK_MESSAGE;
/// Custom window message (`WM_APP + 2`) delivered by `OsAppearanceListener`.
pub const WM_APP_APPEARANCE: u32 = DEFAULT_APPEARANCE_WAKEUP_MESSAGE;
/// Custom window message (`WM_APP + 3`) posted by background MTA workers to wake
/// the UI STA event loop without polling.
pub const WM_APP_WAKE: u32 = 0x8003;
/// Custom window message (`WM_APP + 4`) requesting a clean exit from the STA loop.
pub const WM_APP_QUIT: u32 = 0x8004;

/// Timer identifier for optional periodic `--debug-overlay` HUD refreshes.
pub const DEBUG_HUD_TIMER_ID: usize = 1;
/// Timer identifier for bounded headless CI smoke-test auto-exit (`--smoke-exit-ms`).
pub const SMOKE_EXIT_TIMER_ID: usize = 2;

/// High-level event delivered by [`CoreMessageHost`] to the Core Runner STA loop.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CoreHostEvent {
    /// Background MTA worker pushed work into the UI queue (`WM_APP_WAKE`).
    Wake,
    /// User interacted with the System Tray icon (`NOTIFYICON_VERSION_4`).
    Tray(TrayCallbackEvent),
    /// Explorer restarted and broadcast `"TaskbarCreated"`; re-add the tray icon.
    TaskbarCreated,
    /// A registered global hotkey fired (`WM_HOTKEY`).
    Hotkey {
        /// Application hotkey ID (`wParam`).
        id: i32,
    },
    /// Physical display topology, resolution, or monitor arrangement changed (`WM_DISPLAYCHANGE`).
    DisplayChanged,
    /// Reactive OS appearance, accessibility, or Battery Saver state changed.
    AppearanceChanged(AppearanceChangeReason),
    /// A host timer elapsed (`WM_TIMER`).
    Timer {
        /// Timer identifier (`wParam`).
        id: usize,
    },
    /// Windows session logoff/shutdown or explicit window close requested (`WM_ENDSESSION` / `WM_CLOSE`).
    SessionEnding,
    /// Clean loop termination requested (`WM_QUIT` / `WM_APP_QUIT`).
    Quit,
}

/// Control-flow directive returned by the STA event callback.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CoreLoopControl {
    /// Continue processing events.
    Continue,
    /// Exit the message loop cleanly after finishing the current batch.
    Exit,
}

#[cfg(windows)]
mod win {
    use core::cell::RefCell;
    use core::mem::{DropGuard, size_of};
    use core::ptr::{null, null_mut};
    use std::collections::VecDeque;
    use std::sync::Arc;
    use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};

    use ijad_core::WindowId;

    use crate::appearance::{
        AppearanceChangeReason, AppearanceWindowMessageKind, classify_appearance_window_message,
        decode_power_saving_broadcast, is_relevant_setting_change_section,
    };
    use crate::bindings::{
        CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW, GWLP_USERDATA,
        GetMessageW, GetModuleHandleW, GetWindowLongPtrW, HINSTANCE, HWND, KillTimer, LPARAM,
        LRESULT, MSG, PM_REMOVE, PeekMessageW, PostMessageW, RegisterClassExW, SetTimer,
        SetWindowLongPtrW, TranslateMessage, UnregisterClassW, WM_CLOSE, WM_DESTROY,
        WM_DISPLAYCHANGE, WM_ENDSESSION, WM_HOTKEY, WM_QUERYENDSESSION, WM_QUIT, WM_TIMER,
        WNDCLASSEXW, WS_POPUP,
    };
    use crate::error::{Win32Error, Win32Result};
    use crate::raii::catch_ffi_panic;
    use crate::shell::tray::{TrayCallbackEvent, register_taskbar_created_message};
    use crate::wide::{from_wide_null_terminated, to_wide_null};

    use super::{
        CoreHostEvent, CoreLoopControl, WM_APP_APPEARANCE, WM_APP_QUIT, WM_APP_TRAY, WM_APP_WAKE,
    };

    static NEXT_HOST_CLASS_SEQ: AtomicU64 = AtomicU64::new(1);

    /// Heap-allocated per-window state stored in `GWLP_USERDATA`.
    struct HostWindowState {
        taskbar_created_msg: Option<u32>,
        queue: RefCell<VecDeque<CoreHostEvent>>,
    }

    impl HostWindowState {
        fn push(&self, event: CoreHostEvent) {
            if let Ok(mut queue) = self.queue.try_borrow_mut() {
                queue.push_back(event);
            }
        }

        fn drain_into(&self, out: &mut Vec<CoreHostEvent>) {
            if let Ok(mut queue) = self.queue.try_borrow_mut() {
                out.extend(queue.drain(..));
            }
        }
    }

    /// Thread-safe handle allowing MTA background threads (IPC server, config
    /// watcher) to wake the Core Runner STA event loop without polling.
    #[derive(Debug, Clone)]
    pub struct CoreHostWakeHandle {
        raw_hwnd: usize,
        alive: Arc<AtomicBool>,
    }

    impl CoreHostWakeHandle {
        /// Posts [`WM_APP_WAKE`] to wake the STA `GetMessageW` loop immediately.
        ///
        /// Returns `Ok(false)` harmlessly if the host window has already shut down.
        pub fn wake(&self) -> Win32Result<bool> {
            self.post(WM_APP_WAKE, 0, 0)
        }

        /// Posts [`WM_APP_QUIT`] to request a clean exit of the STA message loop.
        pub fn request_quit(&self) -> Win32Result<bool> {
            self.post(WM_APP_QUIT, 0, 0)
        }

        /// Posts an arbitrary custom window message if the host is still alive.
        pub fn post(&self, msg: u32, wparam: usize, lparam: isize) -> Win32Result<bool> {
            if !self.alive.load(Ordering::Acquire) || self.raw_hwnd == 0 {
                return Ok(false);
            }
            // SAFETY: `self.alive` is cleared before `DestroyWindow` runs on the
            // STA thread; `PostMessageW` is thread-safe and handles race-closed
            // handles gracefully by returning 0.
            let ok = unsafe { PostMessageW(self.raw_hwnd as HWND, msg, wparam, lparam) };
            if ok == 0 {
                if !self.alive.load(Ordering::Acquire) {
                    return Ok(false);
                }
                return Err(Win32Error::last_os_error("PostMessageW"));
            }
            Ok(true)
        }

        /// Returns `true` while the owning [`CoreMessageHost`] has not yet dropped.
        #[must_use]
        pub fn is_alive(&self) -> bool {
            self.alive.load(Ordering::Acquire)
        }
    }

    /// RAII hidden top-level STA control window hosting System Tray callbacks,
    /// `TaskbarCreated` recovery, `WM_HOTKEY`, `WM_DISPLAYCHANGE`, reactive OS
    /// appearance/power broadcasts, and wake-on-demand `WM_APP_WAKE` dispatch.
    pub struct CoreMessageHost {
        hwnd: HWND,
        hinstance: HINSTANCE,
        class_name: Vec<u16>,
        alive: Arc<AtomicBool>,
        state_ptr: *mut HostWindowState,
        taskbar_created_msg: Option<u32>,
    }

    impl core::fmt::Debug for CoreMessageHost {
        fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
            f.debug_struct("CoreMessageHost")
                .field("window_id", &self.window_id())
                .field("taskbar_created_msg", &self.taskbar_created_msg)
                .field("alive", &self.alive.load(Ordering::Relaxed))
                .finish()
        }
    }

    impl CoreMessageHost {
        /// Creates a new hidden top-level `WS_POPUP` STA control window on the
        /// calling UI thread.
        pub fn create(title: &str) -> Win32Result<Self> {
            // SAFETY: `GetModuleHandleW(null)` returns the current executable's
            // module handle and requires no cleanup.
            let hinstance = unsafe { GetModuleHandleW(null()) };
            if hinstance.is_null() {
                return Err(Win32Error::last_os_error("GetModuleHandleW"));
            }

            let taskbar_created_msg = register_taskbar_created_message().ok();
            let seq = NEXT_HOST_CLASS_SEQ.fetch_add(1, Ordering::Relaxed);
            let class_str = format!("ItsJustADock.CoreHost.{}.{seq}", std::process::id());
            let class_name = to_wide_null("window_class", &class_str)?;
            let title_wide = to_wide_null("window_title", title)?;

            let wc = WNDCLASSEXW {
                cbSize: size_of::<WNDCLASSEXW>() as u32,
                lpfnWndProc: Some(core_host_wnd_proc),
                hInstance: hinstance,
                lpszClassName: class_name.as_ptr(),
                ..WNDCLASSEXW::default()
            };

            // SAFETY: `wc` is fully initialized with valid `cbSize`, `hInstance`,
            // `lpfnWndProc`, and NUL-terminated `lpszClassName`.
            let atom = unsafe { RegisterClassExW(&wc) };
            if atom == 0 {
                return Err(Win32Error::last_os_error("RegisterClassExW"));
            }

            let class_ptr = class_name.as_ptr();
            let class_guard = DropGuard::new((), |()| {
                // SAFETY: `class_name` outlives `class_guard`, and `atom != 0`
                // confirmed registration against `hinstance`.
                unsafe {
                    let _ = UnregisterClassW(class_ptr, hinstance);
                }
            });

            // SAFETY: Class was just registered; creates an invisible top-level
            // `WS_POPUP` window capable of receiving `HWND_BROADCAST` messages
            // such as `TaskbarCreated` and `WM_SETTINGCHANGE`.
            let hwnd = unsafe {
                CreateWindowExW(
                    0,
                    class_name.as_ptr(),
                    title_wide.as_ptr(),
                    WS_POPUP,
                    0,
                    0,
                    0,
                    0,
                    null_mut(),
                    null_mut(),
                    hinstance,
                    null_mut(),
                )
            };
            if hwnd.is_null() {
                return Err(Win32Error::last_os_error("CreateWindowExW"));
            }

            DropGuard::dismiss(class_guard);

            let state_ptr = Box::into_raw(Box::new(HostWindowState {
                taskbar_created_msg,
                queue: RefCell::new(VecDeque::with_capacity(32)),
            }));

            // SAFETY: `hwnd` is exclusively owned by `self` on this STA thread;
            // `state_ptr` remains valid until cleared and reclaimed in `Drop`.
            unsafe {
                let _ = SetWindowLongPtrW(hwnd, GWLP_USERDATA, state_ptr as isize);
            }

            Ok(Self {
                hwnd,
                hinstance,
                class_name,
                alive: Arc::new(AtomicBool::new(true)),
                state_ptr,
                taskbar_created_msg,
            })
        }

        /// Returns the opaque cross-platform [`WindowId`] wrapping this `HWND`.
        #[must_use]
        pub fn window_id(&self) -> WindowId {
            WindowId(self.hwnd as usize as u64)
        }

        /// Returns the registered `"TaskbarCreated"` message ID, if available.
        #[must_use]
        pub const fn taskbar_created_msg(&self) -> Option<u32> {
            self.taskbar_created_msg
        }

        /// Creates a cloneable cross-thread [`CoreHostWakeHandle`].
        #[must_use]
        pub fn wake_handle(&self) -> CoreHostWakeHandle {
            CoreHostWakeHandle {
                raw_hwnd: self.hwnd as usize,
                alive: Arc::clone(&self.alive),
            }
        }

        /// Starts or resets a Win32 timer on this host window (`SetTimer`).
        pub fn set_timer(&self, timer_id: usize, interval_ms: u32) -> Win32Result<()> {
            let clamped = interval_ms.max(1);
            // SAFETY: `self.hwnd` is a live window owned by `self` on this STA thread.
            let res = unsafe { SetTimer(self.hwnd, timer_id, clamped, None) };
            if res == 0 {
                return Err(Win32Error::last_os_error("SetTimer"));
            }
            Ok(())
        }

        /// Stops a Win32 timer previously started via [`Self::set_timer`].
        pub fn kill_timer(&self, timer_id: usize) {
            // SAFETY: `self.hwnd` is a live window owned by `self`; `KillTimer`
            // is a harmless no-op if `timer_id` is not active.
            unsafe {
                let _ = KillTimer(self.hwnd, timer_id);
            }
        }

        /// Drains all currently queued Win32 messages without blocking
        /// (`PeekMessageW(..., PM_REMOVE)`), dispatching decoded
        /// [`CoreHostEvent`]s to `on_event`.
        ///
        /// Ideal for deterministic headless Windows CI tests.
        pub fn pump_pending<F>(&self, mut on_event: F) -> CoreLoopControl
        where
            F: FnMut(CoreHostEvent) -> CoreLoopControl,
        {
            let mut msg = MSG::default();
            let mut batch = Vec::new();
            let mut saw_quit = false;

            loop {
                // SAFETY: `msg` is a valid writable `MSG` on the calling STA thread.
                let has_msg = unsafe { PeekMessageW(&mut msg, null_mut(), 0, 0, PM_REMOVE as u32) };
                if has_msg == 0 {
                    break;
                }
                if msg.message == WM_QUIT as u32 {
                    saw_quit = true;
                    break;
                }
                // SAFETY: Standard Win32 STA message dispatch for `msg`.
                unsafe {
                    let _ = TranslateMessage(&msg);
                    let _ = DispatchMessageW(&msg);
                }
            }

            self.drain_events(&mut batch);
            if saw_quit {
                batch.push(CoreHostEvent::Quit);
            }

            for event in batch {
                let is_quit = matches!(event, CoreHostEvent::Quit);
                if matches!(on_event(event), CoreLoopControl::Exit) || is_quit {
                    return CoreLoopControl::Exit;
                }
            }
            CoreLoopControl::Continue
        }

        /// Runs the blocking wake-on-demand Win32 STA event loop (`GetMessageW`),
        /// consuming **0.0% idle CPU** while waiting for OS notifications or
        /// [`CoreHostWakeHandle::wake`] signals.
        pub fn run_loop<F>(&self, mut on_event: F) -> Win32Result<()>
        where
            F: FnMut(CoreHostEvent) -> CoreLoopControl,
        {
            let mut msg = MSG::default();
            let mut batch = Vec::with_capacity(16);

            loop {
                // Drain any events queued before entering `GetMessageW`.
                self.drain_events(&mut batch);
                for event in batch.drain(..) {
                    let is_quit = matches!(event, CoreHostEvent::Quit);
                    if matches!(on_event(event), CoreLoopControl::Exit) || is_quit {
                        return Ok(());
                    }
                }

                // SAFETY: `msg` is a valid writable `MSG`; `GetMessageW` blocks
                // until a message arrives for this STA thread (0.0% idle CPU).
                let status = unsafe { GetMessageW(&mut msg, null_mut(), 0, 0) };
                if status == -1 {
                    return Err(Win32Error::last_os_error("GetMessageW"));
                }
                if status == 0 {
                    // Received `WM_QUIT`.
                    let _ = on_event(CoreHostEvent::Quit);
                    return Ok(());
                }

                // SAFETY: Standard Win32 STA message translation & dispatch.
                unsafe {
                    let _ = TranslateMessage(&msg);
                    let _ = DispatchMessageW(&msg);
                }

                self.drain_events(&mut batch);
                for event in batch.drain(..) {
                    let is_quit = matches!(event, CoreHostEvent::Quit);
                    if matches!(on_event(event), CoreLoopControl::Exit) || is_quit {
                        return Ok(());
                    }
                }
            }
        }

        fn drain_events(&self, out: &mut Vec<CoreHostEvent>) {
            if !self.state_ptr.is_null() {
                // SAFETY: `self.state_ptr` is owned by `self` on this STA thread
                // and remains alive until `Drop` destroys the window.
                let state = unsafe { &*self.state_ptr };
                state.drain_into(out);
            }
        }
    }

    impl Drop for CoreMessageHost {
        fn drop(&mut self) {
            // Prevent background threads from posting further messages.
            self.alive.store(false, Ordering::Release);

            if !self.hwnd.is_null() {
                // Clear `GWLP_USERDATA` before destroying the window so
                // `WM_DESTROY`/`WM_NCDESTROY` callbacks cannot touch freed state.
                // SAFETY: `self.hwnd` is still valid on this STA thread.
                unsafe {
                    let _ = SetWindowLongPtrW(self.hwnd, GWLP_USERDATA, 0);
                    let _ = DestroyWindow(self.hwnd);
                }
                self.hwnd = null_mut();
            }

            if !self.state_ptr.is_null() {
                // SAFETY: `GWLP_USERDATA` was cleared and `DestroyWindow` has
                // completed, so `self` holds exclusive ownership of `state_ptr`.
                unsafe {
                    let _ = Box::from_raw(self.state_ptr);
                }
                self.state_ptr = null_mut();
            }

            // SAFETY: `self.class_name` is a NUL-terminated class name registered
            // against `self.hinstance` in `create`.
            unsafe {
                let _ = UnregisterClassW(self.class_name.as_ptr(), self.hinstance);
            }
        }
    }

    unsafe extern "system" fn core_host_wnd_proc(
        hwnd: HWND,
        msg: u32,
        wparam: usize,
        lparam: LPARAM,
    ) -> LRESULT {
        catch_ffi_panic(0, || {
            // SAFETY: `hwnd` is a live window whose `GWLP_USERDATA` stores either
            // `0` or the live `*mut HostWindowState` owned by `CoreMessageHost`.
            let raw_ptr =
                unsafe { GetWindowLongPtrW(hwnd, GWLP_USERDATA) } as *const HostWindowState;
            let state = if raw_ptr.is_null() {
                None
            } else {
                // SAFETY: `CoreMessageHost` clears `GWLP_USERDATA` before dropping
                // `HostWindowState`, so non-null pointers are valid for this call.
                Some(unsafe { &*raw_ptr })
            };

            if let Some(st) = state {
                if st.taskbar_created_msg.is_some_and(|tb| tb == msg) {
                    st.push(CoreHostEvent::TaskbarCreated);
                    return 0;
                }

                match msg {
                    WM_APP_WAKE => {
                        st.push(CoreHostEvent::Wake);
                        return 0;
                    }
                    WM_APP_TRAY => {
                        st.push(CoreHostEvent::Tray(TrayCallbackEvent::parse_v4(
                            wparam, lparam,
                        )));
                        return 0;
                    }
                    WM_APP_APPEARANCE => {
                        st.push(CoreHostEvent::AppearanceChanged(
                            AppearanceChangeReason::from_wakeup_code(wparam),
                        ));
                        return 0;
                    }
                    WM_APP_QUIT => {
                        st.push(CoreHostEvent::Quit);
                        return 0;
                    }
                    _ => {}
                }

                if let Some(kind) = classify_appearance_window_message(msg, wparam) {
                    match kind {
                        AppearanceWindowMessageKind::SettingChange => {
                            let relevant = if lparam == 0 {
                                is_relevant_setting_change_section(None)
                            } else {
                                // SAFETY: For `WM_SETTINGCHANGE`, non-null `lparam`
                                // points to a NUL-terminated UTF-16 section name.
                                let section = unsafe { read_wide_lparam_bounded(lparam, 128) };
                                is_relevant_setting_change_section(Some(section.as_str()))
                            };
                            if relevant {
                                st.push(CoreHostEvent::AppearanceChanged(
                                    AppearanceChangeReason::SystemSettingsChanged,
                                ));
                            }
                        }
                        AppearanceWindowMessageKind::ThemeChanged
                        | AppearanceWindowMessageKind::SysColorChanged => {
                            st.push(CoreHostEvent::AppearanceChanged(
                                AppearanceChangeReason::SystemSettingsChanged,
                            ));
                        }
                        AppearanceWindowMessageKind::DwmColorizationChanged => {
                            st.push(CoreHostEvent::AppearanceChanged(
                                AppearanceChangeReason::DwmColorizationChanged,
                            ));
                        }
                        AppearanceWindowMessageKind::PowerSettingChanged => {
                            // SAFETY: `classify_appearance_window_message` verified
                            // `WM_POWERBROADCAST` + `PBT_POWERSETTINGCHANGE`.
                            if unsafe { decode_power_saving_broadcast(lparam) }.is_some() {
                                st.push(CoreHostEvent::AppearanceChanged(
                                    AppearanceChangeReason::PowerSavingStatusChanged,
                                ));
                            }
                        }
                    }
                }

                match msg as i32 {
                    WM_HOTKEY => {
                        st.push(CoreHostEvent::Hotkey { id: wparam as i32 });
                        return 0;
                    }
                    WM_DISPLAYCHANGE => {
                        st.push(CoreHostEvent::DisplayChanged);
                    }
                    WM_TIMER => {
                        st.push(CoreHostEvent::Timer { id: wparam });
                        return 0;
                    }
                    WM_QUERYENDSESSION => {
                        // Allow Windows logoff/shutdown cleanly.
                        return 1;
                    }
                    WM_ENDSESSION => {
                        if wparam != 0 {
                            st.push(CoreHostEvent::SessionEnding);
                        }
                        return 0;
                    }
                    WM_CLOSE => {
                        st.push(CoreHostEvent::SessionEnding);
                        return 0;
                    }
                    WM_DESTROY => {
                        st.push(CoreHostEvent::Quit);
                        return 0;
                    }
                    _ => {}
                }
            }

            // SAFETY: Standard Win32 `DefWindowProcW` fallback for unhandled messages.
            unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
        })
    }

    /// Reads at most `max_units` UTF-16 code units from a Win32 `LPARAM` string pointer.
    ///
    /// # Safety
    ///
    /// `lparam` must be either `0` or a valid pointer to a NUL-terminated UTF-16
    /// string for the duration of the `WndProc` call.
    unsafe fn read_wide_lparam_bounded(lparam: LPARAM, max_units: usize) -> String {
        if lparam == 0 {
            return String::new();
        }
        let ptr = lparam as *const u16;
        let mut units = Vec::new();
        for offset in 0..max_units {
            // SAFETY: Caller guarantees `ptr` points to a NUL-terminated UTF-16
            // string; reading stops immediately at the first NUL or `max_units`.
            let ch = unsafe { *ptr.add(offset) };
            if ch == 0 {
                break;
            }
            units.push(ch);
        }
        units.push(0);
        from_wide_null_terminated(&units)
    }
}

#[cfg(windows)]
pub use win::{CoreHostWakeHandle, CoreMessageHost};
