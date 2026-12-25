//! `PerMonitorV2` DPI awareness bootstrap and per-window / per-monitor DPI
//! queries (`docs/TECHNICAL_DESIGN.md` Section 5 & `RESEARCH.md` Topic 36).

/// Outcome of requesting `DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2` at process
/// startup.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DpiBootstrapStatus {
    /// Successfully switched the process into `PerMonitorV2` DPI awareness.
    Enabled,
    /// Process was already locked into Per-Monitor DPI awareness (for example,
    /// via the application or MSIX manifest).
    AlreadyConfigured,
}

#[cfg(windows)]
mod win {
    use ijad_core::{DpiScale, WindowId};

    use crate::bindings::{
        DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, DPI_AWARENESS_PER_MONITOR_AWARE,
        ERROR_ACCESS_DENIED, GetAwarenessFromDpiAwarenessContext, GetDpiForMonitor,
        GetDpiForSystem, GetDpiForWindow, GetLastError, GetThreadDpiAwarenessContext, HMONITOR,
        HWND, MDT_EFFECTIVE_DPI, SetProcessDpiAwarenessContext,
    };
    use crate::error::{Win32Error, Win32Result};

    use super::DpiBootstrapStatus;

    /// Enables `DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2` for the current process.
    ///
    /// If Windows returns `ERROR_ACCESS_DENIED` because the executable/MSIX
    /// manifest (or an earlier startup call) already locked DPI awareness, verifies
    /// that the active context is Per-Monitor aware and returns
    /// [`DpiBootstrapStatus::AlreadyConfigured`].
    pub fn enable_per_monitor_v2_dpi() -> Win32Result<DpiBootstrapStatus> {
        // SAFETY: `SetProcessDpiAwarenessContext` takes the predefined sentinel
        // `DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2` and has no pointer aliasing
        // requirements.
        let ok =
            unsafe { SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2) };
        if ok != 0 {
            return Ok(DpiBootstrapStatus::Enabled);
        }

        // SAFETY: Reads calling thread's Win32 last-error code.
        let err_code = unsafe { GetLastError() };
        if err_code == ERROR_ACCESS_DENIED as u32 {
            // SAFETY: Both functions query immutable thread DPI context state.
            let awareness = unsafe {
                let ctx = GetThreadDpiAwarenessContext();
                GetAwarenessFromDpiAwarenessContext(ctx)
            };
            if awareness == DPI_AWARENESS_PER_MONITOR_AWARE {
                return Ok(DpiBootstrapStatus::AlreadyConfigured);
            }
        }

        Err(Win32Error::from_win32_code(
            "SetProcessDpiAwarenessContext",
            err_code,
        ))
    }

    /// Queries the system DPI as a validated [`DpiScale`].
    #[must_use]
    pub fn dpi_for_system() -> DpiScale {
        // SAFETY: `GetDpiForSystem` takes no arguments and returns logical system DPI.
        let dpi = unsafe { GetDpiForSystem() };
        DpiScale::from_dpi(dpi)
    }

    /// Queries the effective `PerMonitorV2` DPI for a Win32 `HWND` wrapped in [`WindowId`].
    pub fn dpi_for_window(window: WindowId) -> Win32Result<DpiScale> {
        let hwnd = window.0 as usize as HWND;
        if hwnd.is_null() {
            return Err(Win32Error::InvalidParameter {
                name: "window",
                reason: "WindowId must refer to a non-null HWND".to_owned(),
            });
        }
        // SAFETY: `hwnd` is non-null; `GetDpiForWindow` returns 0 if invalid.
        let dpi = unsafe { GetDpiForWindow(hwnd) };
        if dpi == 0 {
            return Err(Win32Error::last_os_error("GetDpiForWindow"));
        }
        Ok(DpiScale::from_dpi(dpi))
    }

    /// Queries the effective DPI (`MDT_EFFECTIVE_DPI`) for a Win32 `HMONITOR`.
    ///
    /// # Safety
    ///
    /// `hmonitor` must be a valid `HMONITOR` handle obtained from Win32 display
    /// enumeration (for example, `EnumDisplayMonitors`).
    pub unsafe fn dpi_for_monitor(hmonitor: HMONITOR) -> Win32Result<DpiScale> {
        if hmonitor.is_null() {
            return Err(Win32Error::InvalidParameter {
                name: "hmonitor",
                reason: "HMONITOR must not be null".to_owned(),
            });
        }
        let mut dpi_x: u32 = 0;
        let mut dpi_y: u32 = 0;
        // SAFETY: Caller upholds `hmonitor` validity; `dpi_x` and `dpi_y` are
        // valid writable pointers.
        let hr = unsafe { GetDpiForMonitor(hmonitor, MDT_EFFECTIVE_DPI, &mut dpi_x, &mut dpi_y) };
        if hr < 0 {
            return Err(Win32Error::from_hresult("GetDpiForMonitor", hr));
        }
        Ok(DpiScale::from_dpi(dpi_x))
    }
}

#[cfg(windows)]
pub use win::{dpi_for_monitor, dpi_for_system, dpi_for_window, enable_per_monitor_v2_dpi};
