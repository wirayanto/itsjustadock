//! SDDL-locked Windows Named Pipe IPC adapters.

pub mod named_pipe;

pub use named_pipe::{
    DEFAULT_CONNECT_TIMEOUT, DEFAULT_MAX_PIPE_INSTANCES, DEFAULT_PIPE_BUFFER_BYTES,
    LOCAL_PIPE_NAMESPACE, MAX_PIPE_NAME_LEN, NamedPipeConfig, validate_pipe_path,
};
#[cfg(windows)]
pub use named_pipe::{
    NamedPipeClient, NamedPipeConnection, NamedPipeServer, NamedPipeShutdownHandle,
};
