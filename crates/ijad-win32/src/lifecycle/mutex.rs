//! Per-user single-instance Named Mutex (`Local\ItsJustADock.CoreRunner.<sid>`)
//! (`docs/TECHNICAL_DESIGN.md` Section 1 & `RESEARCH.md` Topic 40).

use crate::error::{Win32Error, Win32Result};
use crate::security::canonicalize_sid;

/// Canonical Win32 `Local\` namespace prefix for the Core Runner single-instance mutex.
pub const SINGLE_INSTANCE_MUTEX_PREFIX: &str = r"Local\ItsJustADock.CoreRunner.";

/// Maximum length accepted for a Windows kernel mutex object name (`MAX_PATH`).
pub const MAX_MUTEX_NAME_LEN: usize = 260;

/// Builds the canonical per-user single-instance Named Mutex identifier:
/// `Local\ItsJustADock.CoreRunner.<user-sid>`.
pub fn mutex_name_for_sid(user_sid: &str) -> Win32Result<String> {
    let canonical_sid = canonicalize_sid(user_sid)?;
    let name = format!("{SINGLE_INSTANCE_MUTEX_PREFIX}{canonical_sid}");
    validate_mutex_name(&name)?;
    Ok(name)
}

/// Validates a Win32 Named Mutex object name (non-empty, bounded length, no NULs,
/// optional single `Local\` or `Global\` namespace prefix with no extra backslashes).
pub fn validate_mutex_name(name: &str) -> Win32Result<()> {
    if name.is_empty() || name.len() > MAX_MUTEX_NAME_LEN {
        return Err(Win32Error::InvalidParameter {
            name: "mutex_name",
            reason: format!("mutex name must be 1..={MAX_MUTEX_NAME_LEN} characters"),
        });
    }
    if name.contains('\0') {
        return Err(Win32Error::InvalidParameter {
            name: "mutex_name",
            reason: "mutex name must not contain NUL characters".to_owned(),
        });
    }
    let leaf = name
        .strip_prefix(r"Local\")
        .or_else(|| name.strip_prefix(r"Global\"))
        .unwrap_or(name);
    if leaf.is_empty() || leaf.contains('\\') {
        return Err(Win32Error::InvalidParameter {
            name: "mutex_name",
            reason: "mutex leaf name must be non-empty and contain no backslashes".to_owned(),
        });
    }
    Ok(())
}

#[cfg(windows)]
mod win {
    use core::ptr::null_mut;

    use crate::bindings::{CreateMutexW, ERROR_ALREADY_EXISTS, GetLastError, ReleaseMutex};
    use crate::error::{Win32Error, Win32Result};
    use crate::raii::OwnedHandle;
    use crate::security::{SecurityDescriptor, current_user_sid};
    use crate::wide::to_wide_null;

    use super::{mutex_name_for_sid, validate_mutex_name};

    /// Result of attempting to acquire the Core Runner single-instance lock.
    #[derive(Debug)]
    pub enum SingleInstanceLock {
        /// This process owns the single-instance lock until the guard is dropped.
        Acquired(SingleInstanceGuard),
        /// Another process already owns the single-instance mutex (`ERROR_ALREADY_EXISTS`).
        AlreadyRunning,
    }

    impl SingleInstanceLock {
        /// Returns `true` if this process acquired the single-instance lock.
        #[must_use]
        pub const fn is_acquired(&self) -> bool {
            matches!(self, Self::Acquired(_))
        }

        /// Returns `true` if another instance already holds the lock.
        #[must_use]
        pub const fn is_already_running(&self) -> bool {
            matches!(self, Self::AlreadyRunning)
        }

        /// Extracts the [`SingleInstanceGuard`] if acquired.
        #[must_use]
        pub fn into_guard(self) -> Option<SingleInstanceGuard> {
            match self {
                Self::Acquired(guard) => Some(guard),
                Self::AlreadyRunning => None,
            }
        }
    }

    /// RAII guard holding ownership of a Win32 Named Mutex.
    ///
    /// Releases the mutex (`ReleaseMutex`) and closes its kernel handle
    /// (`CloseHandle`) deterministically on [`Drop`].
    #[derive(Debug)]
    pub struct SingleInstanceGuard {
        name: String,
        handle: OwnedHandle,
    }

    impl SingleInstanceGuard {
        /// Acquires the canonical per-user Core Runner mutex
        /// (`Local\ItsJustADock.CoreRunner.<sid>`) protected by owner-only SDDL.
        pub fn acquire_for_current_user() -> Win32Result<SingleInstanceLock> {
            let sid = current_user_sid()?;
            let name = mutex_name_for_sid(&sid)?;
            let sd = SecurityDescriptor::for_owner_sid(&sid)?;
            Self::acquire_named(&name, Some(&sd))
        }

        /// Acquires a named Win32 mutex with an optional [`SecurityDescriptor`].
        ///
        /// If the mutex already exists (`ERROR_ALREADY_EXISTS`), closes the
        /// duplicate handle immediately and returns [`SingleInstanceLock::AlreadyRunning`].
        pub fn acquire_named(
            name: &str,
            security: Option<&SecurityDescriptor>,
        ) -> Win32Result<SingleInstanceLock> {
            validate_mutex_name(name)?;
            let wide_name = to_wide_null("mutex_name", name)?;
            let mut sec_attrs = security.map(SecurityDescriptor::as_security_attributes);
            let attrs_ptr = sec_attrs.as_mut().map_or(null_mut(), core::ptr::from_mut);

            // SAFETY: `wide_name` is a NUL-terminated UTF-16 object name and
            // `attrs_ptr` (when non-null) borrows `security` for the call duration.
            let raw = unsafe { CreateMutexW(attrs_ptr, 1, wide_name.as_ptr()) };

            // Capture `GetLastError()` immediately before any other Win32 calls.
            // SAFETY: Reads calling thread's last-error slot.
            let last_err = unsafe { GetLastError() };

            // SAFETY: `raw` was just returned by `CreateMutexW` and is owned by us.
            let handle = unsafe { OwnedHandle::from_raw(raw) }
                .ok_or_else(|| Win32Error::from_win32_code("CreateMutexW", last_err))?;

            if last_err == ERROR_ALREADY_EXISTS as u32 {
                // Another instance created the mutex first; drop our duplicate
                // handle without calling `ReleaseMutex` (we do not own it).
                drop(handle);
                return Ok(SingleInstanceLock::AlreadyRunning);
            }

            Ok(SingleInstanceLock::Acquired(Self {
                name: name.to_owned(),
                handle,
            }))
        }

        /// Returns the acquired Win32 Named Mutex identifier.
        #[must_use]
        pub fn name(&self) -> &str {
            &self.name
        }
    }

    impl Drop for SingleInstanceGuard {
        fn drop(&mut self) {
            // SAFETY: `SingleInstanceGuard` is only constructed when `CreateMutexW`
            // created the mutex with `bInitialOwner = TRUE` (`last_err != ERROR_ALREADY_EXISTS`),
            // so releasing before `OwnedHandle` closes the handle is sound.
            unsafe {
                let _ = ReleaseMutex(self.handle.as_raw());
            }
        }
    }
}

#[cfg(windows)]
pub use win::{SingleInstanceGuard, SingleInstanceLock};
