//! Typed Win32, COM/WinRT, and adapter errors for `ijad-win32`.

use thiserror::Error;

/// Result alias for `ijad-win32` operations.
pub type Win32Result<T> = Result<T, Win32Error>;

/// Errors produced by `ijad-win32` RAII wrappers and Windows 11 OS adapters.
#[derive(Debug, Error)]
pub enum Win32Error {
    /// A Win32 API call failed with a non-zero system error code (`GetLastError`).
    #[error("Win32 `{operation}` failed (error {code:#010X}): {message}")]
    Os {
        /// Win32 API or wrapper operation that failed.
        operation: &'static str,
        /// Raw Win32 error code (`WIN32_ERROR`).
        code: u32,
        /// Human-readable OS error message.
        message: String,
    },

    /// A COM or WinRT API call returned a failing `HRESULT`.
    #[error("COM/WinRT `{operation}` failed (HRESULT {code:#010X}): {message}")]
    Hresult {
        /// COM/WinRT API or wrapper operation that failed.
        operation: &'static str,
        /// Raw signed 32-bit `HRESULT`.
        code: i32,
        /// Human-readable error message.
        message: String,
    },

    /// Caller supplied an invalid parameter (for example, empty name or interior NUL).
    #[error("invalid parameter `{name}`: {reason}")]
    InvalidParameter {
        /// Parameter name.
        name: &'static str,
        /// Validation failure reason.
        reason: String,
    },

    /// Rejected Windows SID string.
    #[error("invalid Windows SID `{sid}`: {reason}")]
    InvalidSid {
        /// Rejected SID string.
        sid: String,
        /// Validation failure reason.
        reason: String,
    },

    /// Global hotkey binding referenced a key name without a supported Win32 VK mapping.
    #[error("unsupported Win32 virtual key `{key}`")]
    UnsupportedHotkeyKey {
        /// Unmapped key token from `HotkeyBinding`.
        key: String,
    },

    /// Global hotkey chord is already claimed by another application or registration.
    #[error("hotkey conflict for `{action}` ({binding}): {reason}")]
    HotkeyConflict {
        /// Logical hotkey action identifier.
        action: String,
        /// Canonical hotkey chord string.
        binding: String,
        /// Conflict explanation.
        reason: String,
    },

    /// Auto-start cannot be modified under the active packaging or policy mode.
    #[error("auto-start unavailable: {reason}")]
    AutoStartUnsupported {
        /// Explanation (for example, Portable mode or Group Policy restriction).
        reason: String,
    },

    /// Native Windows API was invoked on a non-Windows build target.
    #[error("`{operation}` requires Windows 11")]
    UnsupportedPlatform {
        /// Operation name.
        operation: &'static str,
    },

    /// Underlying `ijad-ipc` framing, protocol, or endpoint error.
    #[error(transparent)]
    Ipc(#[from] ijad_ipc::IpcError),

    /// Underlying `ijad-core` domain validation error.
    #[error(transparent)]
    Core(#[from] ijad_core::CoreError),

    /// Underlying standard I/O error.
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),
}

impl Win32Error {
    /// Returns the raw Win32 error code when this error originated from a Win32 failure.
    #[must_use]
    pub const fn win32_code(&self) -> Option<u32> {
        match self {
            Self::Os { code, .. } => Some(*code),
            _ => None,
        }
    }

    /// Constructs a [`Win32Error::Os`] from an explicit Win32 error code.
    #[cfg(windows)]
    #[must_use]
    pub fn from_win32_code(operation: &'static str, code: u32) -> Self {
        let win_err =
            windows_result::Error::from_hresult(windows_result::WIN32_ERROR(code).to_hresult());
        Self::Os {
            operation,
            code,
            message: win_err.message(),
        }
    }

    /// Constructs a [`Win32Error::Os`] from the calling thread's `GetLastError()`.
    #[cfg(windows)]
    #[must_use]
    pub fn last_os_error(operation: &'static str) -> Self {
        // SAFETY: `GetLastError` has no preconditions and reads the current thread's
        // last-error slot from the TEB.
        let code = unsafe { crate::bindings::GetLastError() };
        Self::from_win32_code(operation, code)
    }

    /// Constructs a [`Win32Error::Hresult`] from a `windows_result::Error`.
    #[cfg(windows)]
    #[must_use]
    pub fn from_windows_error(operation: &'static str, err: windows_result::Error) -> Self {
        Self::Hresult {
            operation,
            code: err.code().0,
            message: err.message(),
        }
    }

    /// Constructs a [`Win32Error::Hresult`] from a raw signed `HRESULT`.
    #[cfg(windows)]
    #[must_use]
    pub fn from_hresult(operation: &'static str, hresult: i32) -> Self {
        let err = windows_result::Error::from_hresult(windows_result::HRESULT(hresult));
        Self::Hresult {
            operation,
            code: hresult,
            message: err.message(),
        }
    }
}
