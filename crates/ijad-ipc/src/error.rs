//! Typed IPC framing, serialization, validation, and transport errors.

use thiserror::Error;

/// Result alias for `ijad-ipc` operations.
pub type IpcResult<T> = Result<T, IpcError>;

/// Errors produced while validating IPC endpoints, encoding/decoding 4-byte
/// length-prefixed frames, parsing `protocol_version = 1` JSON payloads, or
/// communicating across an IPC transport.
#[derive(Debug, Error)]
pub enum IpcError {
    /// Declared or encoded frame length was zero bytes.
    #[error("IPC frame payload length must be greater than zero")]
    EmptyFrame,

    /// Frame payload exceeds the hard safety cap (default 1 MiB).
    #[error("IPC frame exceeded maximum size ({actual_bytes} > {max_bytes} bytes)")]
    FrameTooLarge {
        /// Declared or observed payload byte count.
        actual_bytes: usize,
        /// Configured hard upper bound in bytes.
        max_bytes: usize,
    },

    /// Incremental decoder buffer exceeded its configured safety ceiling before
    /// a valid frame boundary could be completed.
    #[error(
        "IPC frame decoder buffer exceeded maximum capacity ({buffered_bytes} > {max_bytes} bytes)"
    )]
    BufferOverflow {
        /// Pending buffered byte count.
        buffered_bytes: usize,
        /// Configured buffer capacity cap in bytes.
        max_bytes: usize,
    },

    /// Stream ended mid-frame (partial 4-byte header or truncated payload).
    #[error("truncated IPC frame: expected {expected_bytes} bytes, got {actual_bytes}")]
    TruncatedFrame {
        /// Expected byte count for the header or payload.
        expected_bytes: usize,
        /// Actual bytes received before EOF or slice end.
        actual_bytes: usize,
    },

    /// A frame slice contained unexpected trailing bytes after a complete frame.
    #[error("unexpected {trailing_bytes} trailing bytes after complete IPC frame")]
    TrailingBytes {
        /// Number of unconsumed trailing bytes.
        trailing_bytes: usize,
    },

    /// Frame payload bytes are not valid UTF-8.
    #[error("IPC frame payload is not valid UTF-8: {0}")]
    InvalidUtf8(#[from] std::str::Utf8Error),

    /// Frame payload failed JSON deserialization.
    #[error("malformed IPC JSON payload: {message}")]
    InvalidJson {
        /// Underlying JSON parser error description.
        message: String,
    },

    /// Failed to serialize an [`IpcEnvelope`](crate::protocol::envelope::IpcEnvelope) to JSON.
    #[error("failed to serialize IPC JSON payload: {message}")]
    JsonSerialize {
        /// Underlying JSON serializer error description.
        message: String,
    },

    /// Envelope declared a `protocol_version` other than the supported version (`1`).
    #[error("unsupported IPC protocol_version `{found}` (expected `{expected}`)")]
    UnsupportedProtocolVersion {
        /// Version number present in the incoming envelope.
        found: u32,
        /// Version supported by this crate (`1`).
        expected: u32,
    },

    /// Semantic validation failed on a decoded or outgoing message field.
    #[error("invalid IPC field `{field}`: {reason}")]
    Validation {
        /// Field name or dotted path that failed validation.
        field: &'static str,
        /// Human-readable validation failure reason.
        reason: String,
    },

    /// Invalid Windows SID or Named Pipe endpoint specification.
    #[error("invalid IPC endpoint `{endpoint}`: {reason}")]
    InvalidEndpoint {
        /// Rejected SID or pipe path string.
        endpoint: String,
        /// Reason the endpoint or SID failed validation.
        reason: String,
    },

    /// Peer closed the IPC connection before the requested operation completed.
    #[error("IPC connection closed by peer")]
    ConnectionClosed,

    /// Underlying transport or byte-stream I/O error.
    #[error("IPC transport I/O error: {0}")]
    Io(#[from] std::io::Error),

    /// Transport-specific failure not representable as `std::io::Error`.
    #[error("IPC transport error: {0}")]
    Transport(String),
}
