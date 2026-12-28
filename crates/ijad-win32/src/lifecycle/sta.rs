//! COM STA apartment RAII guard (`OleInitialize` / `OleUninitialize`), process
//! private memory diagnostics (`K32GetProcessMemoryInfo`), and OS locale query
//! (`GetUserDefaultLocaleName`) for the Core Runner (`P0-09`).

/// Process working-set and private commit memory telemetry returned by
/// `K32GetProcessMemoryInfo` (`PROCESS_MEMORY_COUNTERS_EX`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct ProcessMemoryStats {
    /// Current working set size in bytes (`WorkingSetSize`).
    pub working_set_bytes: u64,
    /// Current private memory usage / commit in bytes (`PrivateUsage`).
    pub private_usage_bytes: u64,
}

/// Normalizes a BCP-47 OS locale tag (e.g., `"id_ID"`, `"en-US"`, `"id-ID"`)
/// into a canonical hyphenated ASCII tag, returning `None` for empty or
/// malformed inputs.
#[must_use]
pub fn normalize_locale_tag(raw: &str) -> Option<String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() || trimmed.len() > 85 {
        return None;
    }
    let normalized = trimmed.replace('_', "-");
    if normalized
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || c == '-')
    {
        Some(normalized)
    } else {
        None
    }
}

#[cfg(windows)]
mod win {
    use core::mem::size_of;
    use core::ptr::null_mut;

    use crate::bindings::{
        GetCurrentProcess, GetUserDefaultLocaleName, K32GetProcessMemoryInfo, OleInitialize,
        OleUninitialize, PROCESS_MEMORY_COUNTERS_EX,
    };
    use crate::error::{Win32Error, Win32Result};
    use crate::wide::from_wide_null_terminated;

    use super::{ProcessMemoryStats, normalize_locale_tag};

    /// `S_OK` (`0x00000000`).
    const HRESULT_S_OK: i32 = 0;
    /// `S_FALSE` (`0x00000001`) — apartment already initialized on this thread;
    /// still requires a balanced `OleUninitialize` call.
    const HRESULT_S_FALSE: i32 = 1;
    /// `RPC_E_CHANGED_MODE` (`0x80010106`) — thread already initialized in MTA.
    const HRESULT_RPC_E_CHANGED_MODE: i32 = 0x8001_0106_u32 as i32;

    /// Windows `LOCALE_NAME_MAX_LENGTH` (`85` UTF-16 code units including NUL).
    const LOCALE_NAME_MAX_LEN: usize = 85;

    /// RAII guard for COM STA + OLE initialization on the Core Runner UI thread
    /// (`TECHNICAL_DESIGN.md` Section 3: `OleInitialize` / `OleUninitialize`).
    ///
    /// Guarantees balanced `OleUninitialize` on [`Drop`] whenever `OleInitialize`
    /// returned `S_OK` or `S_FALSE`.
    #[derive(Debug)]
    pub struct StaApartmentGuard {
        should_uninitialize: bool,
    }

    impl StaApartmentGuard {
        /// Initializes COM Single-Threaded Apartment (STA) + OLE support on the
        /// calling thread.
        ///
        /// Returns an error if the calling thread is already initialized as MTA
        /// (`RPC_E_CHANGED_MODE`) or if `OleInitialize` fails.
        pub fn init() -> Win32Result<Self> {
            // SAFETY: Passing `null_mut()` is the sole documented argument to
            // `OleInitialize` on the calling UI thread.
            let hr = unsafe { OleInitialize(null_mut()) };
            match hr {
                HRESULT_S_OK | HRESULT_S_FALSE => Ok(Self {
                    should_uninitialize: true,
                }),
                HRESULT_RPC_E_CHANGED_MODE => Err(Win32Error::Hresult {
                    operation: "OleInitialize",
                    code: hr,
                    message: "calling thread is already initialized in COM MTA mode (STA required)"
                        .to_owned(),
                }),
                other => Err(Win32Error::Hresult {
                    operation: "OleInitialize",
                    code: other,
                    message: format!("OleInitialize failed with HRESULT 0x{:08X}", other as u32),
                }),
            }
        }
    }

    impl Drop for StaApartmentGuard {
        fn drop(&mut self) {
            if self.should_uninitialize {
                self.should_uninitialize = false;
                // SAFETY: `StaApartmentGuard::init` succeeded with `S_OK` or
                // `S_FALSE` on this thread, so one matching `OleUninitialize`
                // balances the apartment reference count cleanly.
                unsafe {
                    OleUninitialize();
                }
            }
        }
    }

    /// Queries the current process's working set and private commit memory
    /// counters via `K32GetProcessMemoryInfo` (`PROCESS_MEMORY_COUNTERS_EX`).
    pub fn current_process_memory_stats() -> Win32Result<ProcessMemoryStats> {
        let mut counters = PROCESS_MEMORY_COUNTERS_EX {
            cb: size_of::<PROCESS_MEMORY_COUNTERS_EX>() as u32,
            ..PROCESS_MEMORY_COUNTERS_EX::default()
        };

        // SAFETY: `GetCurrentProcess` returns the pseudo-handle `-1`; `counters`
        // is layout-compatible with `PROCESS_MEMORY_COUNTERS` as documented by
        // Win32 `GetProcessMemoryInfo` when `cb == size_of::<PROCESS_MEMORY_COUNTERS_EX>()`.
        let ok = unsafe {
            K32GetProcessMemoryInfo(
                GetCurrentProcess(),
                (&mut counters as *mut PROCESS_MEMORY_COUNTERS_EX)
                    .cast::<crate::bindings::PROCESS_MEMORY_COUNTERS>(),
                counters.cb,
            )
        };
        if ok == 0 {
            return Err(Win32Error::last_os_error("K32GetProcessMemoryInfo"));
        }

        Ok(ProcessMemoryStats {
            working_set_bytes: counters.WorkingSetSize as u64,
            private_usage_bytes: counters.PrivateUsage as u64,
        })
    }

    /// Queries the active Windows user default BCP-47 locale name (e.g.,
    /// `"en-US"` or `"id-ID"`) via `GetUserDefaultLocaleName`.
    #[must_use]
    pub fn current_user_locale_name() -> Option<String> {
        let mut buf = [0u16; LOCALE_NAME_MAX_LEN];
        // SAFETY: `buf` is a writable UTF-16 buffer of `LOCALE_NAME_MAX_LEN` code units.
        let written = unsafe { GetUserDefaultLocaleName(buf.as_mut_ptr(), buf.len() as i32) };
        if written <= 0 {
            return None;
        }
        let raw = from_wide_null_terminated(&buf);
        normalize_locale_tag(&raw)
    }
}

#[cfg(windows)]
pub use win::{StaApartmentGuard, current_process_memory_stats, current_user_locale_name};
