#![forbid(unsafe_code)]
//! Versioned JSON IPC protocol (`protocol_version = 1`), 4-byte little-endian
//! length-prefixed framing codec, Named Pipe endpoint/SDDL builders, and
//! transport-agnostic client/server traits for `ItsJustADock` (Layer 2).
//!
//! ## Clean Architecture Modules
//!
//! - [`error`] — Typed framing, UTF-8, JSON, protocol-version, validation, and
//!   transport errors ([`IpcError`], [`IpcResult`]).
//! - [`endpoint`] — Validated Windows Named Pipe paths
//!   (`\\.\pipe\itsjustadock-<user-sid>-v1`) and strict owner-only SDDL security
//!   descriptors (`D:(A;;GA;;;OW)(A;;GA;;;<user-sid>)`).
//! - [`protocol`] — `protocol_version = 1` wire envelope ([`IpcEnvelope`]) and
//!   all 4 message categories: [`IpcCommand`], [`PreviewPatch`], [`StateSnapshot`],
//!   and [`IpcEvent`].
//! - [`codec`] — `[u32 LE len (<= 1 MiB)][UTF-8 JSON]` [`FrameCodec`] and
//!   incremental [`FrameDecoder`].
//! - [`transport`] — Hexagonal [`IpcClient`] / [`IpcServer`] / [`IpcConnection`]
//!   / [`IpcHandler`] traits, deterministic 60 Hz [`PreviewPatchThrottler`], and
//!   pure-Rust [`InMemoryIpcServer`] / [`InMemoryIpcClient`] for testing.
//!
//! This crate is strictly `#![forbid(unsafe_code)]` and compiles/tests
//! deterministically on both Linux and Windows (`x64` & `ARM64`).

pub mod codec;
pub mod endpoint;
pub mod error;
pub mod protocol;
pub mod transport;

pub use codec::{
    FRAME_HEADER_LEN, FrameCodec, FrameDecoder, MAX_FRAME_PAYLOAD_BYTES, decode_envelope,
    decode_frame, encode_envelope, encode_frame, read_envelope_opt, read_frame_opt, write_envelope,
    write_frame,
};
pub use endpoint::{
    IpcEndpointConfig, MAX_SID_LEN, MAX_SID_SUB_AUTHORITIES, PIPE_NAME_PREFIX,
    PIPE_PROTOCOL_SUFFIX, parse_sid_from_pipe_name, pipe_name_for_sid, pipe_sddl_for_sid,
    validate_windows_sid,
};
pub use error::{IpcError, IpcResult};
pub use protocol::{
    DockSummary, FlavourPreviewOverrides, HotkeyConflict, IPC_PROTOCOL_VERSION,
    InstalledFlavourSummary, InstalledWidgetSummary, IpcCommand, IpcEnvelope, IpcEvent, IpcMessage,
    IpcMessageKind, LuauErrorCard, LuauErrorKind, MAX_IPC_PATH_BYTES, ModuleStatus, PreviewPatch,
    StateSnapshot, WidgetRuntimeKind,
};
pub use transport::{
    DEFAULT_PREVIEW_MAX_HZ, DEFAULT_PREVIEW_MIN_INTERVAL, InMemoryIpcClient, InMemoryIpcConnection,
    InMemoryIpcServer, IpcClient, IpcConnection, IpcHandler, IpcServer, PreviewPatchThrottler,
    serve_connection,
};

/// Semantic crate version reported by the workspace.
pub const CRATE_VERSION: &str = env!("CARGO_PKG_VERSION");
