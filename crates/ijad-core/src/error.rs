//! Domain and hexagonal boundary error types for `ItsJustADock`.

use thiserror::Error;

/// Unified error type across pure-logic crates and hexagonal OS adapters.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum CoreError {
    /// Failed to parse a color literal or color component.
    #[error("invalid color: {0}")]
    InvalidColor(String),

    /// A caller supplied an out-of-range or malformed parameter.
    #[error("invalid parameter `{name}`: {reason}")]
    InvalidParameter {
        /// Name of the offending parameter.
        name: &'static str,
        /// Human-readable reason for rejection.
        reason: String,
    },

    /// Malformed or disallowed URL.
    #[error("invalid URL: {0}")]
    InvalidUrl(String),

    /// An outbound HTTP request targeted a domain outside the approved allowlist.
    #[error("domain not in allowlist: {domain}")]
    DomainNotAllowed {
        /// Rejected host or domain name.
        domain: String,
    },

    /// A domain exceeded its configured token-bucket rate limit.
    #[error("rate limited for domain `{domain}`; retry after {retry_after_ms} ms")]
    RateLimited {
        /// Throttled domain name.
        domain: String,
        /// Suggested delay before retrying, in milliseconds.
        retry_after_ms: u64,
    },

    /// An HTTP or IPC payload exceeded the configured hard byte cap.
    #[error("response exceeded maximum size ({actual_bytes} > {limit_bytes} bytes)")]
    ResponseTooLarge {
        /// Configured hard size limit in bytes.
        limit_bytes: usize,
        /// Observed or declared payload size in bytes.
        actual_bytes: usize,
    },

    /// Requested resource, window, monitor, or file does not exist.
    #[error("not found: {0}")]
    NotFound(String),

    /// Operation denied by permissions, sandbox policy, or OS security.
    #[error("permission denied: {0}")]
    PermissionDenied(String),

    /// Operation timed out.
    #[error("operation timed out: {0}")]
    Timeout(String),

    /// I/O failure across filesystem, pipe, or network boundaries.
    #[error("I/O error: {0}")]
    Io(String),

    /// Underlying platform / Win32 / COM failure translated at the OS boundary.
    #[error("platform error: {0}")]
    Platform(String),

    /// Requested capability is unsupported on the current platform or mode.
    #[error("unsupported operation: {0}")]
    Unsupported(String),
}

/// Convenience result alias for `ijad-core` and hexagonal adapters.
pub type CoreResult<T> = Result<T, CoreError>;
