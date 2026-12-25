//! Transport-agnostic IPC hexagonal traits, 60 Hz preview patch throttler, and
//! in-memory loopback transport for cross-platform testing.

pub mod memory;
pub mod throttle;
pub mod traits;

pub use memory::{InMemoryIpcClient, InMemoryIpcConnection, InMemoryIpcServer};
pub use throttle::{DEFAULT_PREVIEW_MAX_HZ, DEFAULT_PREVIEW_MIN_INTERVAL, PreviewPatchThrottler};
pub use traits::{IpcClient, IpcConnection, IpcHandler, IpcServer, serve_connection};
