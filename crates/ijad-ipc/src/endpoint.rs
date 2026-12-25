//! Named Pipe endpoint naming and SDDL security descriptor builders
//! (`docs/TECHNICAL_DESIGN.md` Section 8).
//!
//! All IPC endpoints follow `\\.\pipe\itsjustadock-<user-sid>-v1` and restrict
//! access exclusively to the owner and active user SID via SDDL
//! `D:(A;;GA;;;OW)(A;;GA;;;<user-sid>)`.

use crate::error::{IpcError, IpcResult};

/// Canonical Windows Named Pipe prefix for `ItsJustADock`.
pub const PIPE_NAME_PREFIX: &str = r"\\.\pipe\itsjustadock-";

/// Protocol-version suffix appended to every v1 Named Pipe endpoint.
pub const PIPE_PROTOCOL_SUFFIX: &str = "-v1";

/// Maximum length accepted for a Windows SID string (`S-1-<auth>-<subauth>...`).
///
/// Windows SIDs support at most 15 sub-authorities (`u32`, up to 10 digits each),
/// so canonical strings never exceed 184 ASCII characters.
pub const MAX_SID_LEN: usize = 184;

/// Maximum number of sub-authorities allowed in a canonical Windows SID.
pub const MAX_SID_SUB_AUTHORITIES: usize = 15;

/// Validated Named Pipe endpoint name and SDDL security descriptor for a single
/// Windows user SID.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct IpcEndpointConfig {
    user_sid: String,
    pipe_name: String,
    sddl: String,
}

impl IpcEndpointConfig {
    /// Builds a validated [`IpcEndpointConfig`] for `user_sid`.
    ///
    /// Rejects non-canonical SIDs or strings containing SDDL/path metacharacters
    /// (`(`, `)`, `;`, `\`, whitespace, NUL) to prevent SDDL injection and pipe
    /// path traversal.
    pub fn for_user_sid(user_sid: &str) -> IpcResult<Self> {
        let normalized = normalize_and_validate_sid(user_sid)?;
        let pipe_name = format!("{PIPE_NAME_PREFIX}{normalized}{PIPE_PROTOCOL_SUFFIX}");
        let sddl = format!("D:(A;;GA;;;OW)(A;;GA;;;{normalized})");
        Ok(Self {
            user_sid: normalized,
            pipe_name,
            sddl,
        })
    }

    /// Returns the normalized canonical Windows user SID (e.g. `S-1-5-21-...`).
    #[must_use]
    pub fn user_sid(&self) -> &str {
        &self.user_sid
    }

    /// Returns the full Windows Named Pipe path (`\\.\pipe\itsjustadock-<sid>-v1`).
    #[must_use]
    pub fn pipe_name(&self) -> &str {
        &self.pipe_name
    }

    /// Returns the strict owner-only SDDL security descriptor string
    /// (`D:(A;;GA;;;OW)(A;;GA;;;<sid>)`).
    #[must_use]
    pub fn sddl(&self) -> &str {
        &self.sddl
    }
}

/// Validates that `sid` is a canonical Windows SID (`S-1-<authority>-<subauth>...`).
pub fn validate_windows_sid(sid: &str) -> IpcResult<()> {
    let _ = normalize_and_validate_sid(sid)?;
    Ok(())
}

/// Constructs the canonical v1 Named Pipe endpoint path for `user_sid`:
/// `\\.\pipe\itsjustadock-<user-sid>-v1`.
pub fn pipe_name_for_sid(user_sid: &str) -> IpcResult<String> {
    let normalized = normalize_and_validate_sid(user_sid)?;
    Ok(format!(
        "{PIPE_NAME_PREFIX}{normalized}{PIPE_PROTOCOL_SUFFIX}"
    ))
}

/// Constructs the strict owner/user-only SDDL security descriptor for `user_sid`:
/// `D:(A;;GA;;;OW)(A;;GA;;;<user-sid>)`.
pub fn pipe_sddl_for_sid(user_sid: &str) -> IpcResult<String> {
    let normalized = normalize_and_validate_sid(user_sid)?;
    Ok(format!("D:(A;;GA;;;OW)(A;;GA;;;{normalized})"))
}

/// Extracts and validates the Windows SID embedded inside a canonical v1 pipe
/// endpoint path (useful when verifying a `--pipe <name>` CLI argument).
pub fn parse_sid_from_pipe_name(pipe_name: &str) -> IpcResult<&str> {
    let Some(without_prefix) = pipe_name.strip_prefix(PIPE_NAME_PREFIX) else {
        return Err(IpcError::InvalidEndpoint {
            endpoint: pipe_name.to_owned(),
            reason: format!("pipe name must start with `{PIPE_NAME_PREFIX}`"),
        });
    };
    let Some(raw_sid) = without_prefix.strip_suffix(PIPE_PROTOCOL_SUFFIX) else {
        return Err(IpcError::InvalidEndpoint {
            endpoint: pipe_name.to_owned(),
            reason: format!("pipe name must end with `{PIPE_PROTOCOL_SUFFIX}`"),
        });
    };
    if raw_sid != raw_sid.trim() || !raw_sid.starts_with("S-1-") {
        return Err(IpcError::InvalidEndpoint {
            endpoint: pipe_name.to_owned(),
            reason: "pipe name must embed an uppercase canonical `S-1-...` SID".to_owned(),
        });
    }
    validate_windows_sid(raw_sid)?;
    Ok(raw_sid)
}

fn normalize_and_validate_sid(raw: &str) -> IpcResult<String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() || trimmed.len() > MAX_SID_LEN {
        return Err(IpcError::InvalidEndpoint {
            endpoint: raw.to_owned(),
            reason: format!("SID length must be in 1..={MAX_SID_LEN} ASCII bytes"),
        });
    }
    if !trimmed.is_ascii() {
        return Err(IpcError::InvalidEndpoint {
            endpoint: raw.to_owned(),
            reason: "SID must contain only ASCII characters".to_owned(),
        });
    }

    let mut parts = trimmed.split('-');
    let Some(prefix) = parts.next() else {
        return Err(IpcError::InvalidEndpoint {
            endpoint: raw.to_owned(),
            reason: "missing SID prefix `S`".to_owned(),
        });
    };
    if !prefix.eq_ignore_ascii_case("S") {
        return Err(IpcError::InvalidEndpoint {
            endpoint: raw.to_owned(),
            reason: "SID must begin with `S-1-`".to_owned(),
        });
    }

    let Some(revision) = parts.next() else {
        return Err(IpcError::InvalidEndpoint {
            endpoint: raw.to_owned(),
            reason: "missing SID revision (`1`)".to_owned(),
        });
    };
    if revision != "1" {
        return Err(IpcError::InvalidEndpoint {
            endpoint: raw.to_owned(),
            reason: format!("unsupported SID revision `{revision}` (expected `1`)"),
        });
    }

    let Some(authority) = parts.next() else {
        return Err(IpcError::InvalidEndpoint {
            endpoint: raw.to_owned(),
            reason: "missing SID identifier authority".to_owned(),
        });
    };
    // Identifier authority is a 48-bit unsigned integer (decimal or 0x-hex in Windows SDDL,
    // we require strict canonical decimal representation here).
    if authority.is_empty()
        || !authority.bytes().all(|b| b.is_ascii_digit())
        || authority
            .parse::<u64>()
            .ok()
            .is_none_or(|v| v > 0x0000_FFFF_FFFF_FFFF)
    {
        return Err(IpcError::InvalidEndpoint {
            endpoint: raw.to_owned(),
            reason: format!("invalid SID identifier authority `{authority}`"),
        });
    }

    let sub_authorities: Vec<&str> = parts.collect();
    if sub_authorities.is_empty() || sub_authorities.len() > MAX_SID_SUB_AUTHORITIES {
        return Err(IpcError::InvalidEndpoint {
            endpoint: raw.to_owned(),
            reason: format!(
                "SID must contain 1..={MAX_SID_SUB_AUTHORITIES} sub-authorities, found {}",
                sub_authorities.len()
            ),
        });
    }

    for sub in &sub_authorities {
        if sub.is_empty() || !sub.bytes().all(|b| b.is_ascii_digit()) || sub.parse::<u32>().is_err()
        {
            return Err(IpcError::InvalidEndpoint {
                endpoint: raw.to_owned(),
                reason: format!("invalid SID sub-authority `{sub}`"),
            });
        }
    }

    let mut canonical = String::with_capacity(trimmed.len());
    canonical.push_str("S-1-");
    canonical.push_str(authority);
    for sub in sub_authorities {
        canonical.push('-');
        canonical.push_str(sub);
    }
    Ok(canonical)
}
