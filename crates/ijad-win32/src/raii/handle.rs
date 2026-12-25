//! Strongly-typed RAII wrappers for Win32 handles, local allocations, events,
//! icons, and hidden top-level message windows (`AGENTS.md` Section 5).

#[cfg(windows)]
use core::ffi::c_void;
#[cfg(windows)]
use core::mem::{DropGuard, size_of};
#[cfg(windows)]
use core::ptr::{null, null_mut};
#[cfg(windows)]
use std::sync::atomic::{AtomicU64, Ordering};

#[cfg(windows)]
use ijad_core::WindowId;

#[cfg(windows)]
use crate::bindings::{
    CloseHandle, CreateEventW, CreateWindowExW, DefWindowProcW, DestroyIcon, DestroyWindow,
    GetCurrentProcess, GetModuleHandleW, GetProcessHandleCount, HANDLE, HICON, HINSTANCE, HLOCAL,
    HWND, IDI_APPLICATION, INVALID_HANDLE_VALUE, LPARAM, LRESULT, LoadIconW, LocalFree,
    PostMessageW, RegisterClassExW, ResetEvent, SetEvent, UnregisterClassW, WAIT_FAILED,
    WAIT_OBJECT_0, WAIT_TIMEOUT, WNDCLASSEXW, WS_POPUP, WaitForMultipleObjects,
    WaitForSingleObject,
};
#[cfg(windows)]
use crate::error::{Win32Error, Win32Result};
#[cfg(windows)]
use crate::raii::ffi::catch_ffi_panic;
#[cfg(windows)]
use crate::wide::to_wide_null;

/// Wait outcome for a single Win32 waitable kernel object.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WaitOutcome {
    /// Waitable object entered the signaled state.
    Signaled,
    /// Wait elapsed without the object signaling.
    TimedOut,
}

/// Owned Win32 kernel `HANDLE` closed deterministically via `CloseHandle` on [`Drop`].
///
/// Never stores a null handle or `INVALID_HANDLE_VALUE`.
#[cfg(windows)]
#[derive(Debug)]
pub struct OwnedHandle(HANDLE);

// SAFETY: Win32 kernel handles (events, mutexes, tokens, named pipes) are
// process-scoped integer/pointer tokens safe to move and wait on across threads.
#[cfg(windows)]
unsafe impl Send for OwnedHandle {}
// SAFETY: Shared read-only access to the raw handle value for kernel wait/signal
// calls is thread-safe in Win32.
#[cfg(windows)]
unsafe impl Sync for OwnedHandle {}

#[cfg(windows)]
impl OwnedHandle {
    /// Wraps a newly acquired owned Win32 `HANDLE`.
    ///
    /// Returns `None` if `raw` is null or `INVALID_HANDLE_VALUE`.
    ///
    /// # Safety
    ///
    /// `raw` must either be invalid (null / `INVALID_HANDLE_VALUE`) or a valid,
    /// uniquely owned kernel handle that must be closed with `CloseHandle`.
    #[must_use]
    pub unsafe fn from_raw(raw: HANDLE) -> Option<Self> {
        if raw.is_null() || raw == INVALID_HANDLE_VALUE {
            None
        } else {
            Some(Self(raw))
        }
    }

    /// Returns the underlying raw Win32 `HANDLE` without transferring ownership.
    #[must_use]
    pub const fn as_raw(&self) -> HANDLE {
        self.0
    }

    /// Consumes the guard and returns the raw `HANDLE` without closing it.
    #[must_use]
    pub fn into_raw(self) -> HANDLE {
        let raw = self.0;
        core::mem::forget(self);
        raw
    }
}

#[cfg(windows)]
impl Drop for OwnedHandle {
    fn drop(&mut self) {
        if !self.0.is_null() && self.0 != INVALID_HANDLE_VALUE {
            // SAFETY: `OwnedHandle` exclusively owns a valid kernel handle
            // verified non-null and non-`INVALID_HANDLE_VALUE` on construction.
            unsafe {
                let _ = CloseHandle(self.0);
            }
        }
    }
}

/// Owned `LocalAlloc`-family memory block released via `LocalFree` on [`Drop`].
///
/// Used for buffers allocated by `ConvertSidToStringSidW` and
/// `ConvertStringSecurityDescriptorToSecurityDescriptorW`.
#[cfg(windows)]
#[derive(Debug)]
pub struct OwnedLocalMem(HLOCAL);

// SAFETY: `LocalAlloc`/`LocalFree` operate on the process heap and may be freed
// from any thread in the process.
#[cfg(windows)]
unsafe impl Send for OwnedLocalMem {}
// SAFETY: Read-only access to the underlying immutable allocation is thread-safe.
#[cfg(windows)]
unsafe impl Sync for OwnedLocalMem {}

#[cfg(windows)]
impl OwnedLocalMem {
    /// Wraps a pointer allocated by a Win32 `LocalAlloc`-family API.
    ///
    /// Returns `None` if `raw` is null.
    ///
    /// # Safety
    ///
    /// `raw` must either be null or an exclusively owned allocation valid to
    /// release exactly once via `LocalFree`.
    #[must_use]
    pub unsafe fn from_raw(raw: HLOCAL) -> Option<Self> {
        if raw.is_null() { None } else { Some(Self(raw)) }
    }

    /// Returns the raw non-null pointer without transferring ownership.
    #[must_use]
    pub const fn as_ptr(&self) -> *mut c_void {
        self.0
    }
}

#[cfg(windows)]
impl Drop for OwnedLocalMem {
    fn drop(&mut self) {
        if !self.0.is_null() {
            // SAFETY: `OwnedLocalMem` exclusively owns this `LocalAlloc` block
            // and frees it exactly once.
            unsafe {
                let _ = LocalFree(self.0);
            }
        }
    }
}

/// RAII wrapper for a Win32 synchronization event (`CreateEventW`).
#[cfg(windows)]
#[derive(Debug)]
pub struct OwnedEvent(OwnedHandle);

#[cfg(windows)]
impl OwnedEvent {
    /// Creates an unnamed manual-reset Win32 event object.
    pub fn new_manual_reset(initial_state: bool) -> Win32Result<Self> {
        // SAFETY: Passing null security attributes and null name creates a
        // private unnamed manual-reset event owned by the caller.
        let raw = unsafe { CreateEventW(null_mut(), 1, i32::from(initial_state), null()) };
        // SAFETY: `raw` was just returned by `CreateEventW` and is owned solely by us.
        let handle = unsafe { OwnedHandle::from_raw(raw) }
            .ok_or_else(|| Win32Error::last_os_error("CreateEventW"))?;
        Ok(Self(handle))
    }

    /// Sets the event to the signaled state.
    pub fn set(&self) -> Win32Result<()> {
        // SAFETY: `self.0` holds a valid owned event handle.
        let ok = unsafe { SetEvent(self.0.as_raw()) };
        if ok == 0 {
            return Err(Win32Error::last_os_error("SetEvent"));
        }
        Ok(())
    }

    /// Resets the event to the non-signaled state.
    pub fn reset(&self) -> Win32Result<()> {
        // SAFETY: `self.0` holds a valid owned event handle.
        let ok = unsafe { ResetEvent(self.0.as_raw()) };
        if ok == 0 {
            return Err(Win32Error::last_os_error("ResetEvent"));
        }
        Ok(())
    }

    /// Waits up to `timeout_ms` milliseconds for the event to become signaled.
    pub fn wait(&self, timeout_ms: u32) -> Win32Result<WaitOutcome> {
        // SAFETY: `self.0` holds a valid owned event handle.
        let status = unsafe { WaitForSingleObject(self.0.as_raw(), timeout_ms) };
        if status == WAIT_OBJECT_0 as u32 {
            Ok(WaitOutcome::Signaled)
        } else if status == WAIT_TIMEOUT as u32 {
            Ok(WaitOutcome::TimedOut)
        } else if status == WAIT_FAILED {
            Err(Win32Error::last_os_error("WaitForSingleObject"))
        } else {
            Err(Win32Error::from_win32_code("WaitForSingleObject", status))
        }
    }

    /// Waits for either `self` (returns `Ok(Some(0))`) or `other` (returns `Ok(Some(1))`)
    /// to signal within `timeout_ms` milliseconds.
    pub fn wait_either(&self, other: &Self, timeout_ms: u32) -> Win32Result<Option<usize>> {
        let handles = [self.0.as_raw(), other.0.as_raw()];
        // SAFETY: `handles` points to two valid owned Win32 event handles for
        // the duration of the synchronous wait.
        let status = unsafe { WaitForMultipleObjects(2, handles.as_ptr(), 0, timeout_ms) };
        let base = WAIT_OBJECT_0 as u32;
        if status == base {
            Ok(Some(0))
        } else if status == base + 1 {
            Ok(Some(1))
        } else if status == WAIT_TIMEOUT as u32 {
            Ok(None)
        } else if status == WAIT_FAILED {
            Err(Win32Error::last_os_error("WaitForMultipleObjects"))
        } else {
            Err(Win32Error::from_win32_code(
                "WaitForMultipleObjects",
                status,
            ))
        }
    }

    /// Returns the underlying raw `HANDLE` for `OVERLAPPED::hEvent`.
    #[must_use]
    pub const fn as_raw(&self) -> HANDLE {
        self.0.as_raw()
    }
}

/// Owned Win32 `HICON` destroyed via `DestroyIcon` on [`Drop`].
///
/// Do not wrap shared system stock icons returned by `LoadIconW(NULL, ...)`;
/// use [`BorrowedIcon`] for shared stock handles.
#[cfg(windows)]
#[derive(Debug)]
pub struct OwnedIcon(HICON);

// SAFETY: `HICON` handles are process-global GDI/USER resources.
#[cfg(windows)]
unsafe impl Send for OwnedIcon {}

#[cfg(windows)]
impl OwnedIcon {
    /// Wraps a newly created non-shared `HICON`.
    ///
    /// # Safety
    ///
    /// `raw` must either be null or a uniquely owned `HICON` valid to pass to
    /// `DestroyIcon` once.
    #[must_use]
    pub unsafe fn from_raw(raw: HICON) -> Option<Self> {
        if raw.is_null() { None } else { Some(Self(raw)) }
    }

    /// Returns the underlying raw `HICON`.
    #[must_use]
    pub const fn as_raw(&self) -> HICON {
        self.0
    }
}

#[cfg(windows)]
impl Drop for OwnedIcon {
    fn drop(&mut self) {
        if !self.0.is_null() {
            // SAFETY: `OwnedIcon` exclusively owns a non-shared `HICON`.
            unsafe {
                let _ = DestroyIcon(self.0);
            }
        }
    }
}

/// Non-owning icon handle (for example, shared stock `IDI_APPLICATION` icons
/// that Windows owns and forbids passing to `DestroyIcon`).
#[cfg(windows)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BorrowedIcon(HICON);

#[cfg(windows)]
impl BorrowedIcon {
    /// Loads the shared Windows stock `IDI_APPLICATION` icon.
    pub fn stock_application() -> Win32Result<Self> {
        // SAFETY: Passing null `hInstance` with the predefined `IDI_APPLICATION`
        // integer resource ID loads a shared system icon that must not be destroyed.
        let icon = unsafe { LoadIconW(null_mut(), IDI_APPLICATION.cast::<u16>()) };
        if icon.is_null() {
            return Err(Win32Error::last_os_error("LoadIconW"));
        }
        Ok(Self(icon))
    }

    /// Borrows a raw `HICON` without taking ownership.
    ///
    /// # Safety
    ///
    /// The caller must ensure `raw` remains valid for as long as the icon handle
    /// is used by Win32 APIs.
    #[must_use]
    pub const unsafe fn from_raw(raw: HICON) -> Self {
        Self(raw)
    }

    /// Returns the underlying raw `HICON`.
    #[must_use]
    pub const fn as_raw(self) -> HICON {
        self.0
    }
}

/// RAII hidden top-level owner window (`WS_POPUP`, invisible) suitable for
/// receiving `TaskbarCreated` broadcasts, `WM_HOTKEY`, and `Shell_NotifyIconW`
/// callbacks.
///
/// Unlike `HWND_MESSAGE` message-only windows, a hidden top-level `WS_POPUP`
/// window receives `HWND_BROADCAST` notifications such as `TaskbarCreated` when
/// `explorer.exe` restarts.
#[cfg(windows)]
#[derive(Debug)]
pub struct HiddenMessageWindow {
    hwnd: HWND,
    hinstance: HINSTANCE,
    class_name: Vec<u16>,
}

#[cfg(windows)]
static NEXT_WINDOW_CLASS_SEQ: AtomicU64 = AtomicU64::new(1);

#[cfg(windows)]
impl HiddenMessageWindow {
    /// Registers a unique window class and creates a hidden top-level owner `HWND`
    /// on the calling STA/UI thread.
    pub fn create(title: &str) -> Win32Result<Self> {
        // SAFETY: `GetModuleHandleW(null)` retrieves the current executable's
        // module handle and requires no cleanup.
        let hinstance = unsafe { GetModuleHandleW(null()) };
        if hinstance.is_null() {
            return Err(Win32Error::last_os_error("GetModuleHandleW"));
        }

        let seq = NEXT_WINDOW_CLASS_SEQ.fetch_add(1, Ordering::Relaxed);
        let class_str = format!("ItsJustADock.HiddenHost.{}.{seq}", std::process::id());
        let class_name = to_wide_null("window_class", &class_str)?;
        let title_wide = to_wide_null("window_title", title)?;

        let wc = WNDCLASSEXW {
            cbSize: size_of::<WNDCLASSEXW>() as u32,
            lpfnWndProc: Some(hidden_window_proc),
            hInstance: hinstance,
            lpszClassName: class_name.as_ptr(),
            ..WNDCLASSEXW::default()
        };

        // SAFETY: `wc` is fully initialized with valid `cbSize`, `hInstance`,
        // `lpfnWndProc`, and NUL-terminated `lpszClassName` pointing into `class_name`.
        let atom = unsafe { RegisterClassExW(&wc) };
        if atom == 0 {
            return Err(Win32Error::last_os_error("RegisterClassExW"));
        }

        // Guarantee class unregistration if `CreateWindowExW` fails.
        let class_ptr = class_name.as_ptr();
        let class_guard = DropGuard::new((), |()| {
            // SAFETY: `class_name` outlives `class_guard`, and `atom != 0`
            // confirmed the class was registered on `hinstance`.
            unsafe {
                let _ = UnregisterClassW(class_ptr, hinstance);
            }
        });

        // SAFETY: Class was just registered; `class_name` and `title_wide` are
        // NUL-terminated UTF-16 buffers; creates an invisible top-level popup HWND.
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
        Ok(Self {
            hwnd,
            hinstance,
            class_name,
        })
    }

    /// Returns the raw `HWND`.
    #[must_use]
    pub const fn hwnd(&self) -> HWND {
        self.hwnd
    }

    /// Returns the opaque cross-platform [`WindowId`] wrapping this `HWND`.
    #[must_use]
    pub fn window_id(&self) -> WindowId {
        WindowId(self.hwnd as usize as u64)
    }

    /// Posts an asynchronous message (`PostMessageW`) to wake this window's loop.
    pub fn post_message(&self, msg: u32, wparam: usize, lparam: isize) -> Win32Result<()> {
        // SAFETY: `self.hwnd` is a valid top-level window owned by `self`.
        let ok = unsafe { PostMessageW(self.hwnd, msg, wparam, lparam) };
        if ok == 0 {
            return Err(Win32Error::last_os_error("PostMessageW"));
        }
        Ok(())
    }
}

#[cfg(windows)]
impl Drop for HiddenMessageWindow {
    fn drop(&mut self) {
        if !self.hwnd.is_null() {
            // SAFETY: `self.hwnd` was created by `HiddenMessageWindow::create`
            // and is destroyed once on drop before unregistering its class.
            unsafe {
                let _ = DestroyWindow(self.hwnd);
            }
            self.hwnd = null_mut();
        }
        // SAFETY: `self.class_name` is a NUL-terminated class name registered
        // against `self.hinstance` in `create`.
        unsafe {
            let _ = UnregisterClassW(self.class_name.as_ptr(), self.hinstance);
        }
    }
}

#[cfg(windows)]
unsafe extern "system" fn hidden_window_proc(
    hwnd: HWND,
    msg: u32,
    wparam: usize,
    lparam: LPARAM,
) -> LRESULT {
    catch_ffi_panic(0, || {
        // SAFETY: Standard Win32 `DefWindowProcW` forwarding for an active `HWND`.
        unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
    })
}

/// Queries the current process's open kernel handle count via
/// `GetProcessHandleCount(GetCurrentProcess(), ...)`.
///
/// Used by CI handle-leak regression tests (`AGENTS.md` Section 6) and
/// `--debug-overlay` diagnostics.
#[cfg(windows)]
pub fn current_process_handle_count() -> Win32Result<u32> {
    let mut count: u32 = 0;
    // SAFETY: `GetCurrentProcess` returns the pseudo-handle `-1` (requires no
    // closing), and `count` is a valid writable `u32` pointer.
    let ok = unsafe { GetProcessHandleCount(GetCurrentProcess(), &mut count) };
    if ok == 0 {
        return Err(Win32Error::last_os_error("GetProcessHandleCount"));
    }
    Ok(count)
}
