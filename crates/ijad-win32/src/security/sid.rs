//! Windows user SID discovery and owner-only SDDL security descriptor RAII
//! wrappers (`docs/TECHNICAL_DESIGN.md` Section 8).

use ijad_ipc::{IpcEndpointConfig, pipe_sddl_for_sid};

use crate::error::{Win32Error, Win32Result};

/// Returns the strict owner/active-user SDDL security descriptor string
/// (`D:(A;;GA;;;OW)(A;;GA;;;<sid>)`) after canonicalizing and validating `user_sid`.
pub fn owner_only_sddl_for_sid(user_sid: &str) -> Win32Result<String> {
    pipe_sddl_for_sid(user_sid).map_err(|err| Win32Error::InvalidSid {
        sid: user_sid.to_owned(),
        reason: err.to_string(),
    })
}

/// Validates and returns the canonical uppercase Windows SID string (`S-1-...`).
pub fn canonicalize_sid(user_sid: &str) -> Win32Result<String> {
    let cfg = IpcEndpointConfig::for_user_sid(user_sid).map_err(|err| Win32Error::InvalidSid {
        sid: user_sid.to_owned(),
        reason: err.to_string(),
    })?;
    Ok(cfg.user_sid().to_owned())
}

#[cfg(windows)]
mod win {
    use core::mem::size_of;
    use core::ptr::null_mut;

    use ijad_ipc::{IpcEndpointConfig, MAX_SID_LEN};

    use crate::bindings::{
        ConvertSidToStringSidW, ConvertStringSecurityDescriptorToSecurityDescriptorW,
        ERROR_INSUFFICIENT_BUFFER, GetCurrentProcess, GetLastError, GetTokenInformation,
        OpenProcessToken, PSECURITY_DESCRIPTOR, PWSTR, SDDL_REVISION_1, SECURITY_ATTRIBUTES,
        TOKEN_QUERY, TOKEN_USER, TokenUser,
    };
    use crate::error::{Win32Error, Win32Result};
    use crate::raii::{OwnedHandle, OwnedLocalMem};
    use crate::wide::{from_wide_null_terminated, to_wide_null};

    use super::owner_only_sddl_for_sid;

    /// Queries the current Windows process token's active user SID string
    /// (for example, `"S-1-5-21-..."`), validated against `ijad_ipc`.
    pub fn current_user_sid() -> Win32Result<String> {
        let mut token_raw = null_mut();
        // SAFETY: `GetCurrentProcess()` returns the current process pseudo-handle;
        // `token_raw` receives a new handle closed via `OwnedHandle` below.
        let opened =
            unsafe { OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY as u32, &mut token_raw) };
        if opened == 0 {
            return Err(Win32Error::last_os_error("OpenProcessToken"));
        }
        // SAFETY: `token_raw` was freshly returned by `OpenProcessToken`.
        let token = unsafe { OwnedHandle::from_raw(token_raw) }
            .ok_or_else(|| Win32Error::last_os_error("OpenProcessToken"))?;

        let mut required_bytes: u32 = 0;
        // SAFETY: Querying buffer size with null output pointer and length 0 is
        // documented by `GetTokenInformation` and writes `required_bytes`.
        let probe = unsafe {
            GetTokenInformation(
                token.as_raw(),
                TokenUser,
                null_mut(),
                0,
                &mut required_bytes,
            )
        };
        if probe == 0 {
            // SAFETY: Reads calling thread's last-error code.
            let err = unsafe { GetLastError() };
            if err != ERROR_INSUFFICIENT_BUFFER as u32 {
                return Err(Win32Error::from_win32_code("GetTokenInformation", err));
            }
        }

        if (required_bytes as usize) < size_of::<TOKEN_USER>() {
            return Err(Win32Error::InvalidParameter {
                name: "TokenUser",
                reason: format!(
                    "GetTokenInformation returned undersized buffer ({required_bytes} bytes)"
                ),
            });
        }

        // Allocate `Vec<usize>` so `TOKEN_USER` pointer alignment is guaranteed on
        // both x64 and ARM64.
        let word_len = (required_bytes as usize).div_ceil(size_of::<usize>());
        let mut buffer: Vec<usize> = vec![0; word_len];
        let buffer_bytes = (word_len * size_of::<usize>()) as u32;

        // SAFETY: `buffer` is properly aligned for `TOKEN_USER` and at least
        // `required_bytes` bytes long.
        let ok = unsafe {
            GetTokenInformation(
                token.as_raw(),
                TokenUser,
                buffer.as_mut_ptr().cast(),
                buffer_bytes,
                &mut required_bytes,
            )
        };
        if ok == 0 {
            return Err(Win32Error::last_os_error("GetTokenInformation"));
        }

        // SAFETY: `GetTokenInformation(TokenUser)` populated a valid `TOKEN_USER`
        // structure at the start of `buffer`, whose `User.Sid` points inside `buffer`.
        let user_sid_ptr = unsafe { (*buffer.as_ptr().cast::<TOKEN_USER>()).User.Sid };
        if user_sid_ptr.is_null() {
            return Err(Win32Error::InvalidParameter {
                name: "TokenUser.User.Sid",
                reason: "process token returned null user SID".to_owned(),
            });
        }

        let mut wide_sid_ptr: PWSTR = null_mut();
        // SAFETY: `user_sid_ptr` points to a valid SID inside `buffer`; on success
        // `wide_sid_ptr` is a `LocalAlloc` NUL-terminated UTF-16 string freed via `LocalFree`.
        let converted = unsafe { ConvertSidToStringSidW(user_sid_ptr, &mut wide_sid_ptr) };
        if converted == 0 {
            return Err(Win32Error::last_os_error("ConvertSidToStringSidW"));
        }
        // SAFETY: `wide_sid_ptr` was allocated by `ConvertSidToStringSidW` and
        // must be freed with `LocalFree`.
        let owned_sid_str = unsafe { OwnedLocalMem::from_raw(wide_sid_ptr.cast()) }
            .ok_or_else(|| Win32Error::last_os_error("ConvertSidToStringSidW"))?;

        // Bounded scan up to `MAX_SID_LEN + 1` wide units to find the NUL terminator.
        let mut units = Vec::with_capacity(64);
        let ptr = owned_sid_str.as_ptr().cast::<u16>();
        for offset in 0..=MAX_SID_LEN {
            // SAFETY: `ConvertSidToStringSidW` produces a NUL-terminated UTF-16
            // SID string; stopping at the first `0u16` stays strictly within bounds.
            let unit = unsafe { *ptr.add(offset) };
            if unit == 0 {
                break;
            }
            units.push(unit);
        }

        let raw_sid = from_wide_null_terminated(&units);
        let cfg = IpcEndpointConfig::for_user_sid(&raw_sid)?;
        Ok(cfg.user_sid().to_owned())
    }

    /// Queries the current user's SID and builds the canonical v1 IPC endpoint
    /// (`\\.\pipe\itsjustadock-<sid>-v1`) and strict owner-only SDDL.
    pub fn current_user_ipc_endpoint() -> Win32Result<IpcEndpointConfig> {
        let sid = current_user_sid()?;
        Ok(IpcEndpointConfig::for_user_sid(&sid)?)
    }

    /// RAII wrapper holding a parsed Windows `PSECURITY_DESCRIPTOR` allocated via
    /// `ConvertStringSecurityDescriptorToSecurityDescriptorW` and freed with
    /// `LocalFree` on [`Drop`].
    #[derive(Debug)]
    pub struct SecurityDescriptor {
        raw: OwnedLocalMem,
        sddl: String,
    }

    impl SecurityDescriptor {
        /// Parses an SDDL string into a native Windows `PSECURITY_DESCRIPTOR`.
        pub fn from_sddl(sddl: &str) -> Win32Result<Self> {
            let trimmed = sddl.trim();
            if trimmed.is_empty() {
                return Err(Win32Error::InvalidParameter {
                    name: "sddl",
                    reason: "SDDL string must not be empty".to_owned(),
                });
            }
            let wide = to_wide_null("sddl", trimmed)?;
            let mut sd_ptr: PSECURITY_DESCRIPTOR = null_mut();
            // SAFETY: `wide` is a NUL-terminated UTF-16 SDDL string; on success
            // `sd_ptr` is allocated via `LocalAlloc` and wrapped in `OwnedLocalMem`.
            let ok = unsafe {
                ConvertStringSecurityDescriptorToSecurityDescriptorW(
                    wide.as_ptr(),
                    SDDL_REVISION_1 as u32,
                    &mut sd_ptr,
                    null_mut(),
                )
            };
            if ok == 0 {
                return Err(Win32Error::last_os_error(
                    "ConvertStringSecurityDescriptorToSecurityDescriptorW",
                ));
            }
            // SAFETY: `sd_ptr` was allocated by `ConvertStringSecurityDescriptorToSecurityDescriptorW`.
            let raw = unsafe { OwnedLocalMem::from_raw(sd_ptr) }.ok_or_else(|| {
                Win32Error::last_os_error("ConvertStringSecurityDescriptorToSecurityDescriptorW")
            })?;
            Ok(Self {
                raw,
                sddl: trimmed.to_owned(),
            })
        }

        /// Builds an owner/active-user-only [`SecurityDescriptor`] (`D:(A;;GA;;;OW)(A;;GA;;;<sid>)`).
        pub fn for_owner_sid(user_sid: &str) -> Win32Result<Self> {
            let sddl = owner_only_sddl_for_sid(user_sid)?;
            Self::from_sddl(&sddl)
        }

        /// Builds an owner-only [`SecurityDescriptor`] for the current Windows user.
        pub fn for_current_user() -> Win32Result<Self> {
            let sid = current_user_sid()?;
            Self::for_owner_sid(&sid)
        }

        /// Returns the SDDL string used to construct this security descriptor.
        #[must_use]
        pub fn sddl(&self) -> &str {
            &self.sddl
        }

        /// Constructs a non-inheritable `SECURITY_ATTRIBUTES` structure borrowing
        /// this descriptor.
        ///
        /// The returned `SECURITY_ATTRIBUTES` contains a raw pointer tied to
        /// `self`'s lifetime and must not outlive `&self`.
        #[must_use]
        pub fn as_security_attributes(&self) -> SECURITY_ATTRIBUTES {
            SECURITY_ATTRIBUTES {
                nLength: size_of::<SECURITY_ATTRIBUTES>() as u32,
                lpSecurityDescriptor: self.raw.as_ptr(),
                bInheritHandle: 0,
            }
        }
    }
}

#[cfg(windows)]
pub use win::{SecurityDescriptor, current_user_ipc_endpoint, current_user_sid};
