//! SDDL-locked Windows Named Pipe IPC transport implementing `ijad-ipc`'s
//! hexagonal [`IpcServer`], [`IpcClient`], and [`IpcConnection`] traits
//! (`docs/TECHNICAL_DESIGN.md` Section 8).
//!
//! Security & reliability guarantees:
//! - Every pipe server instance applies an explicit owner-only SDDL security
//!   descriptor (`D:(A;;GA;;;OW)(A;;GA;;;<user-sid>)`) with `bInheritHandle = FALSE`.
//! - Always passes `PIPE_REJECT_REMOTE_CLIENTS` so remote SMB connections are
//!   blocked by the Windows kernel.
//! - Uses `FILE_FLAG_FIRST_PIPE_INSTANCE` on initial bind by default to prevent
//!   endpoint squatting by another process.
//! - Clients dial with `SECURITY_SQOS_PRESENT | SECURITY_IDENTIFICATION` to
//!   prevent privilege impersonation across the pipe.
//! - Overlapped `ConnectNamedPipe` waits simultaneously on a connect event and
//!   a shutdown event, canceling and draining in-flight kernel I/O via
//!   `CancelIoEx` + `GetOverlappedResult` before dropping stack `OVERLAPPED`
//!   structures.

use std::time::Duration;

use ijad_ipc::{FrameCodec, IpcEndpointConfig};

use crate::error::{Win32Error, Win32Result};

/// Required Win32 local Named Pipe namespace prefix (`\\.\pipe\`).
pub const LOCAL_PIPE_NAMESPACE: &str = r"\\.\pipe\";

/// Maximum character length enforced for a Windows Named Pipe path.
pub const MAX_PIPE_NAME_LEN: usize = 256;

/// Default kernel input/output buffer size per Named Pipe instance (64 KiB).
pub const DEFAULT_PIPE_BUFFER_BYTES: u32 = 64 * 1024;

/// Default client connect timeout when waiting on `ERROR_PIPE_BUSY`.
pub const DEFAULT_CONNECT_TIMEOUT: Duration = Duration::from_secs(5);

/// Default maximum concurrent pipe instances (`255` = `PIPE_UNLIMITED_INSTANCES`).
pub const DEFAULT_MAX_PIPE_INSTANCES: u32 = 255;

/// Validates that `pipe_name` is a well-formed local Windows Named Pipe path
/// (`\\.\pipe\<leaf>`), rejecting traversal separators, wildcards, and NULs.
pub fn validate_pipe_path(pipe_name: &str) -> Win32Result<()> {
    if pipe_name.len() > MAX_PIPE_NAME_LEN {
        return Err(Win32Error::InvalidParameter {
            name: "pipe_name",
            reason: format!(
                "pipe name length {} exceeds maximum {MAX_PIPE_NAME_LEN}",
                pipe_name.len()
            ),
        });
    }
    let Some(leaf) = pipe_name.strip_prefix(LOCAL_PIPE_NAMESPACE) else {
        return Err(Win32Error::InvalidParameter {
            name: "pipe_name",
            reason: format!("pipe name must start with `{LOCAL_PIPE_NAMESPACE}`"),
        });
    };
    if leaf.is_empty() {
        return Err(Win32Error::InvalidParameter {
            name: "pipe_name",
            reason: "pipe leaf name must not be empty".to_owned(),
        });
    }
    if leaf
        .chars()
        .any(|c| matches!(c, '\\' | '/' | '*' | '?' | '\0') || c.is_control())
    {
        return Err(Win32Error::InvalidParameter {
            name: "pipe_name",
            reason: "pipe leaf name contains forbidden path/control characters".to_owned(),
        });
    }
    Ok(())
}

/// Configuration for binding a local SDDL-locked [`NamedPipeServer`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NamedPipeConfig {
    pipe_name: String,
    sddl: String,
    in_buffer_bytes: u32,
    out_buffer_bytes: u32,
    max_instances: u32,
    reject_existing_server: bool,
    codec: FrameCodec,
}

impl NamedPipeConfig {
    /// Creates a production [`NamedPipeConfig`] from a validated
    /// [`IpcEndpointConfig`] (`\\.\pipe\itsjustadock-<sid>-v1` + owner-only SDDL).
    #[must_use]
    pub fn from_endpoint(endpoint: &IpcEndpointConfig) -> Self {
        Self {
            pipe_name: endpoint.pipe_name().to_owned(),
            sddl: endpoint.sddl().to_owned(),
            in_buffer_bytes: DEFAULT_PIPE_BUFFER_BYTES,
            out_buffer_bytes: DEFAULT_PIPE_BUFFER_BYTES,
            max_instances: DEFAULT_MAX_PIPE_INSTANCES,
            reject_existing_server: true,
            codec: FrameCodec::new(),
        }
    }

    /// Creates a custom local Named Pipe configuration (validated path + SDDL),
    /// useful for isolated integration test endpoints.
    pub fn custom(pipe_name: &str, sddl: &str) -> Win32Result<Self> {
        validate_pipe_path(pipe_name)?;
        let trimmed_sddl = sddl.trim();
        if trimmed_sddl.is_empty() || trimmed_sddl.contains('\0') {
            return Err(Win32Error::InvalidParameter {
                name: "sddl",
                reason: "SDDL string must be non-empty and contain no NULs".to_owned(),
            });
        }
        Ok(Self {
            pipe_name: pipe_name.to_owned(),
            sddl: trimmed_sddl.to_owned(),
            in_buffer_bytes: DEFAULT_PIPE_BUFFER_BYTES,
            out_buffer_bytes: DEFAULT_PIPE_BUFFER_BYTES,
            max_instances: DEFAULT_MAX_PIPE_INSTANCES,
            reject_existing_server: true,
            codec: FrameCodec::new(),
        })
    }

    /// Overrides the kernel in/out buffer sizes (clamped to `>= 4096` bytes).
    #[must_use]
    pub const fn with_buffer_bytes(mut self, in_bytes: u32, out_bytes: u32) -> Self {
        self.in_buffer_bytes = if in_bytes < 4096 { 4096 } else { in_bytes };
        self.out_buffer_bytes = if out_bytes < 4096 { 4096 } else { out_bytes };
        self
    }

    /// Overrides the maximum simultaneous pipe instances (`1..=255`).
    #[must_use]
    pub const fn with_max_instances(mut self, max_instances: u32) -> Self {
        self.max_instances = if max_instances == 0 {
            1
        } else if max_instances > DEFAULT_MAX_PIPE_INSTANCES {
            DEFAULT_MAX_PIPE_INSTANCES
        } else {
            max_instances
        };
        self
    }

    /// Controls whether initial bind sets `FILE_FLAG_FIRST_PIPE_INSTANCE`.
    #[must_use]
    pub const fn with_reject_existing_server(mut self, reject: bool) -> Self {
        self.reject_existing_server = reject;
        self
    }

    /// Overrides the 4-byte framing codec (e.g., custom payload ceiling in tests).
    #[must_use]
    pub const fn with_codec(mut self, codec: FrameCodec) -> Self {
        self.codec = codec;
        self
    }

    /// Returns the local Named Pipe path.
    #[must_use]
    pub fn pipe_name(&self) -> &str {
        &self.pipe_name
    }

    /// Returns the SDDL security descriptor string enforced on the pipe.
    #[must_use]
    pub fn sddl(&self) -> &str {
        &self.sddl
    }

    /// Returns the configured kernel input buffer size in bytes.
    #[must_use]
    pub const fn in_buffer_bytes(&self) -> u32 {
        self.in_buffer_bytes
    }

    /// Returns the configured kernel output buffer size in bytes.
    #[must_use]
    pub const fn out_buffer_bytes(&self) -> u32 {
        self.out_buffer_bytes
    }

    /// Returns the configured maximum pipe instances (`1..=255`).
    #[must_use]
    pub const fn max_instances(&self) -> u32 {
        self.max_instances
    }

    /// Returns whether `FILE_FLAG_FIRST_PIPE_INSTANCE` is requested on initial bind.
    #[must_use]
    pub const fn reject_existing_server(&self) -> bool {
        self.reject_existing_server
    }

    /// Returns the configured framing codec.
    #[must_use]
    pub const fn codec(&self) -> FrameCodec {
        self.codec
    }
}

#[cfg(windows)]
mod win {
    use core::ptr::null_mut;
    use std::io::{self, ErrorKind, Read, Write};
    use std::sync::Arc;
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::time::{Duration, Instant};

    use ijad_ipc::{
        FrameCodec, IpcClient, IpcConnection, IpcEnvelope, IpcError, IpcResult, IpcServer,
    };

    use crate::bindings::{
        CancelIoEx, ConnectNamedPipe, CreateFileW, CreateNamedPipeW, DisconnectNamedPipe,
        ERROR_BROKEN_PIPE, ERROR_IO_PENDING, ERROR_NO_DATA, ERROR_OPERATION_ABORTED,
        ERROR_PIPE_BUSY, ERROR_PIPE_CONNECTED, ERROR_PIPE_NOT_CONNECTED,
        FILE_FLAG_FIRST_PIPE_INSTANCE, FILE_FLAG_OVERLAPPED, FlushFileBuffers, GENERIC_READ,
        GENERIC_WRITE, GetLastError, GetNamedPipeClientProcessId, GetOverlappedResult, INFINITE,
        OPEN_EXISTING, OVERLAPPED, PIPE_ACCESS_DUPLEX, PIPE_READMODE_BYTE,
        PIPE_REJECT_REMOTE_CLIENTS, PIPE_TYPE_BYTE, PIPE_WAIT, ReadFile, SECURITY_IDENTIFICATION,
        SECURITY_SQOS_PRESENT, WaitNamedPipeW, WriteFile,
    };
    use crate::error::{Win32Error, Win32Result};
    use crate::raii::{OwnedEvent, OwnedHandle};
    use crate::security::{SecurityDescriptor, current_user_ipc_endpoint};
    use crate::wide::to_wide_null;

    use super::{DEFAULT_CONNECT_TIMEOUT, NamedPipeConfig, validate_pipe_path};

    /// Cloneable cross-thread shutdown handle for interrupting a blocking
    /// [`NamedPipeServer::accept`] call cleanly.
    #[derive(Debug, Clone)]
    pub struct NamedPipeShutdownHandle {
        shutdown_flag: Arc<AtomicBool>,
        shutdown_event: Arc<OwnedEvent>,
    }

    impl NamedPipeShutdownHandle {
        /// Signals the associated [`NamedPipeServer`] to stop accepting new
        /// connections and wake any blocked `accept()` call immediately.
        pub fn shutdown(&self) -> Win32Result<()> {
            self.shutdown_flag.store(true, Ordering::Release);
            self.shutdown_event.set()
        }

        /// Returns `true` if shutdown has already been requested.
        #[must_use]
        pub fn is_shutdown(&self) -> bool {
            self.shutdown_flag.load(Ordering::Acquire)
        }
    }

    /// SDDL-locked Windows Named Pipe server implementing [`ijad_ipc::IpcServer`].
    #[derive(Debug)]
    pub struct NamedPipeServer {
        config: NamedPipeConfig,
        wide_pipe_name: Vec<u16>,
        security: SecurityDescriptor,
        pending_pipe: Option<OwnedHandle>,
        connect_event: OwnedEvent,
        shutdown_event: Arc<OwnedEvent>,
        shutdown_flag: Arc<AtomicBool>,
    }

    impl NamedPipeServer {
        /// Queries the current Windows user's SID and binds the canonical v1
        /// Named Pipe (`\\.\pipe\itsjustadock-<sid>-v1`) with owner-only SDDL.
        pub fn bind_for_current_user() -> Win32Result<Self> {
            let endpoint = current_user_ipc_endpoint()?;
            Self::bind(NamedPipeConfig::from_endpoint(&endpoint))
        }

        /// Binds a new SDDL-locked Named Pipe server using `config`.
        ///
        /// Eagerly creates the first listening pipe instance before returning so
        /// clients can connect immediately without a startup race.
        pub fn bind(config: NamedPipeConfig) -> Win32Result<Self> {
            validate_pipe_path(config.pipe_name())?;
            let wide_pipe_name = to_wide_null("pipe_name", config.pipe_name())?;
            let security = SecurityDescriptor::from_sddl(config.sddl())?;
            let connect_event = OwnedEvent::new_manual_reset(false)?;
            let shutdown_event = Arc::new(OwnedEvent::new_manual_reset(false)?);
            let shutdown_flag = Arc::new(AtomicBool::new(false));

            let first_pipe = create_pipe_instance(
                &wide_pipe_name,
                &config,
                &security,
                config.reject_existing_server(),
            )?;

            Ok(Self {
                config,
                wide_pipe_name,
                security,
                pending_pipe: Some(first_pipe),
                connect_event,
                shutdown_event,
                shutdown_flag,
            })
        }

        /// Returns a cloneable handle that can interrupt [`Self::accept`] from
        /// another thread (for example, on Core Runner exit).
        #[must_use]
        pub fn shutdown_handle(&self) -> NamedPipeShutdownHandle {
            NamedPipeShutdownHandle {
                shutdown_flag: Arc::clone(&self.shutdown_flag),
                shutdown_event: Arc::clone(&self.shutdown_event),
            }
        }

        /// Returns the SDDL string protecting this pipe server.
        #[must_use]
        pub fn sddl(&self) -> &str {
            self.config.sddl()
        }

        fn ensure_listening_instance(&mut self) -> Win32Result<OwnedHandle> {
            if let Some(handle) = self.pending_pipe.take() {
                return Ok(handle);
            }
            create_pipe_instance(&self.wide_pipe_name, &self.config, &self.security, false)
        }
    }

    impl Drop for NamedPipeServer {
        fn drop(&mut self) {
            self.shutdown_flag.store(true, Ordering::Release);
            let _ = self.shutdown_event.set();
            self.pending_pipe = None;
        }
    }

    impl IpcServer for NamedPipeServer {
        type Connection = NamedPipeConnection;

        fn endpoint(&self) -> &str {
            self.config.pipe_name()
        }

        fn accept(&mut self) -> IpcResult<Option<Self::Connection>> {
            if self.shutdown_flag.load(Ordering::Acquire) {
                self.pending_pipe = None;
                return Ok(None);
            }

            let pipe = self
                .ensure_listening_instance()
                .map_err(|err| IpcError::Transport(err.to_string()))?;

            self.connect_event
                .reset()
                .map_err(|err| IpcError::Transport(err.to_string()))?;

            let mut overlapped = OVERLAPPED {
                hEvent: self.connect_event.as_raw(),
                ..OVERLAPPED::default()
            };

            // SAFETY: `pipe` is a valid overlapped Named Pipe server handle and
            // `overlapped` remains pinned on this stack frame until completion or
            // explicit `CancelIoEx` + `GetOverlappedResult(..., TRUE)` drain.
            let immediate = unsafe { ConnectNamedPipe(pipe.as_raw(), &mut overlapped) };
            if immediate == 0 {
                // SAFETY: Reads calling thread's Win32 last-error code.
                let err_code = unsafe { GetLastError() };
                if err_code == ERROR_PIPE_CONNECTED as u32 || err_code == ERROR_NO_DATA as u32 {
                    // `ERROR_PIPE_CONNECTED`: client connected between `CreateNamedPipeW`
                    // and `ConnectNamedPipe`.
                    // `ERROR_NO_DATA`: short-lived client (e.g., ShellExt or CLI forwarder)
                    // connected, wrote buffered frame(s), and closed before `ConnectNamedPipe`
                    // ran; unread bytes remain available via `ReadFile` until EOF.
                } else if err_code == ERROR_IO_PENDING as u32 {
                    let signaled = self
                        .connect_event
                        .wait_either(&self.shutdown_event, INFINITE)
                        .map_err(|err| IpcError::Transport(err.to_string()))?;

                    match signaled {
                        Some(0) => {
                            let mut transferred: u32 = 0;
                            // SAFETY: `overlapped` was submitted to `ConnectNamedPipe` on
                            // `pipe` and `connect_event` signaled completion.
                            let ok = unsafe {
                                GetOverlappedResult(
                                    pipe.as_raw(),
                                    &mut overlapped,
                                    &mut transferred,
                                    1,
                                )
                            };
                            if ok == 0 {
                                // SAFETY: Reads calling thread's Win32 last-error code.
                                let res_err = unsafe { GetLastError() };
                                if res_err == ERROR_OPERATION_ABORTED as u32
                                    || self.shutdown_flag.load(Ordering::Acquire)
                                {
                                    return Ok(None);
                                }
                                return Err(IpcError::Io(io::Error::from_raw_os_error(
                                    res_err as i32,
                                )));
                            }
                        }
                        Some(1) => {
                            cancel_and_drain_overlapped(pipe.as_raw(), &mut overlapped);
                            drop(pipe);
                            self.pending_pipe = None;
                            return Ok(None);
                        }
                        _ => {
                            cancel_and_drain_overlapped(pipe.as_raw(), &mut overlapped);
                            return Err(IpcError::Transport(
                                "unexpected wait result in NamedPipeServer::accept".to_owned(),
                            ));
                        }
                    }
                } else {
                    return Err(IpcError::Io(io::Error::from_raw_os_error(err_code as i32)));
                }
            }

            // Pre-create the next listening instance immediately so subsequent
            // clients never encounter a gap with zero listening pipe instances.
            if !self.shutdown_flag.load(Ordering::Acquire)
                && let Ok(next_instance) =
                    create_pipe_instance(&self.wide_pipe_name, &self.config, &self.security, false)
            {
                self.pending_pipe = Some(next_instance);
            }

            let conn = NamedPipeConnection::new(pipe, true, self.config.codec())
                .map_err(|err| IpcError::Transport(err.to_string()))?;
            Ok(Some(conn))
        }

        fn shutdown(&mut self) -> IpcResult<()> {
            self.shutdown_flag.store(true, Ordering::Release);
            self.pending_pipe = None;
            self.shutdown_event
                .set()
                .map_err(|err| IpcError::Transport(err.to_string()))
        }
    }

    /// Windows Named Pipe client connector implementing [`ijad_ipc::IpcClient`].
    #[derive(Debug, Clone, Copy)]
    pub struct NamedPipeClient {
        connect_timeout: Duration,
        codec: FrameCodec,
    }

    impl Default for NamedPipeClient {
        fn default() -> Self {
            Self::new()
        }
    }

    impl NamedPipeClient {
        /// Creates a [`NamedPipeClient`] with the default 5-second busy-wait timeout
        /// and 1 MiB [`FrameCodec`].
        #[must_use]
        pub const fn new() -> Self {
            Self {
                connect_timeout: DEFAULT_CONNECT_TIMEOUT,
                codec: FrameCodec::new(),
            }
        }

        /// Overrides the maximum duration to wait when `ERROR_PIPE_BUSY` is returned.
        #[must_use]
        pub const fn with_connect_timeout(mut self, timeout: Duration) -> Self {
            self.connect_timeout = timeout;
            self
        }

        /// Overrides the 4-byte framing codec.
        #[must_use]
        pub const fn with_codec(mut self, codec: FrameCodec) -> Self {
            self.codec = codec;
            self
        }

        /// Queries the current Windows user's SID and dials the canonical v1
        /// Core Runner Named Pipe (`\\.\pipe\itsjustadock-<sid>-v1`).
        pub fn connect_for_current_user(&self) -> Win32Result<NamedPipeConnection> {
            let endpoint = current_user_ipc_endpoint()?;
            Ok(self.connect(endpoint.pipe_name())?)
        }
    }

    impl IpcClient for NamedPipeClient {
        type Connection = NamedPipeConnection;

        fn connect(&self, endpoint: &str) -> IpcResult<Self::Connection> {
            validate_pipe_path(endpoint).map_err(|err| IpcError::InvalidEndpoint {
                endpoint: endpoint.to_owned(),
                reason: err.to_string(),
            })?;
            let wide_name =
                to_wide_null("endpoint", endpoint).map_err(|err| IpcError::InvalidEndpoint {
                    endpoint: endpoint.to_owned(),
                    reason: err.to_string(),
                })?;

            let deadline = Instant::now() + self.connect_timeout;
            let flags =
                (FILE_FLAG_OVERLAPPED | SECURITY_SQOS_PRESENT | SECURITY_IDENTIFICATION) as u32;
            let access = GENERIC_READ | (GENERIC_WRITE as u32);

            loop {
                // SAFETY: `wide_name` is a NUL-terminated UTF-16 local pipe path;
                // `SECURITY_SQOS_PRESENT | SECURITY_IDENTIFICATION` restricts server
                // impersonation level.
                let raw = unsafe {
                    CreateFileW(
                        wide_name.as_ptr(),
                        access,
                        0,
                        null_mut(),
                        OPEN_EXISTING as u32,
                        flags,
                        null_mut(),
                    )
                };

                // SAFETY: `raw` was just returned by `CreateFileW` and is uniquely owned.
                if let Some(handle) = unsafe { OwnedHandle::from_raw(raw) } {
                    return NamedPipeConnection::new(handle, false, self.codec)
                        .map_err(|err| IpcError::Transport(err.to_string()));
                }

                // SAFETY: Reads calling thread's Win32 last-error code.
                let err_code = unsafe { GetLastError() };
                if err_code == ERROR_PIPE_BUSY as u32 {
                    let now = Instant::now();
                    if now >= deadline {
                        return Err(IpcError::Io(io::Error::new(
                            ErrorKind::TimedOut,
                            format!("timed out waiting for busy pipe `{endpoint}`"),
                        )));
                    }
                    let remaining = deadline.saturating_duration_since(now);
                    let wait_ms = remaining.as_millis().clamp(1, u128::from(u32::MAX - 1)) as u32;
                    // SAFETY: `wide_name` is a NUL-terminated UTF-16 pipe path.
                    let waited = unsafe { WaitNamedPipeW(wide_name.as_ptr(), wait_ms) };
                    if waited == 0 {
                        // SAFETY: Reads calling thread's Win32 last-error code.
                        let wait_err = unsafe { GetLastError() };
                        if wait_err != ERROR_PIPE_BUSY as u32 {
                            return Err(IpcError::Io(io::Error::from_raw_os_error(
                                wait_err as i32,
                            )));
                        }
                    }
                    continue;
                }

                return Err(IpcError::Io(io::Error::from_raw_os_error(err_code as i32)));
            }
        }
    }

    /// Bidirectional framed Windows Named Pipe connection implementing
    /// [`ijad_ipc::IpcConnection`].
    #[derive(Debug)]
    pub struct NamedPipeConnection {
        handle: Option<OwnedHandle>,
        is_server_side: bool,
        read_event: OwnedEvent,
        write_event: OwnedEvent,
        codec: FrameCodec,
    }

    impl NamedPipeConnection {
        fn new(handle: OwnedHandle, is_server_side: bool, codec: FrameCodec) -> Win32Result<Self> {
            let read_event = OwnedEvent::new_manual_reset(false)?;
            let write_event = OwnedEvent::new_manual_reset(false)?;
            Ok(Self {
                handle: Some(handle),
                is_server_side,
                read_event,
                write_event,
                codec,
            })
        }

        /// Queries the connected client's PID via `GetNamedPipeClientProcessId`
        /// (server-side connections only).
        pub fn client_process_id(&self) -> Win32Result<u32> {
            let Some(ref handle) = self.handle else {
                return Err(Win32Error::Ipc(IpcError::ConnectionClosed));
            };
            let mut pid: u32 = 0;
            // SAFETY: `handle` is an open Named Pipe handle and `pid` is writable.
            let ok = unsafe { GetNamedPipeClientProcessId(handle.as_raw(), &mut pid) };
            if ok == 0 {
                return Err(Win32Error::last_os_error("GetNamedPipeClientProcessId"));
            }
            Ok(pid)
        }

        /// Flushes outbound kernel buffers (`FlushFileBuffers`), blocking until
        /// the peer has read all written bytes or closed its end.
        pub fn flush_buffers(&mut self) -> Win32Result<()> {
            let Some(ref handle) = self.handle else {
                return Err(Win32Error::Ipc(IpcError::ConnectionClosed));
            };
            // SAFETY: `handle` is a valid open Named Pipe handle.
            let ok = unsafe { FlushFileBuffers(handle.as_raw()) };
            if ok == 0 {
                return Err(Win32Error::last_os_error("FlushFileBuffers"));
            }
            Ok(())
        }

        /// Forcibly disconnects the server end (`DisconnectNamedPipe`) and closes
        /// the handle immediately, discarding any unread outbound bytes.
        pub fn disconnect_and_close(&mut self) {
            if let Some(handle) = self.handle.take() {
                if self.is_server_side {
                    // SAFETY: `handle` is a valid server-side Named Pipe handle.
                    unsafe {
                        let _ = DisconnectNamedPipe(handle.as_raw());
                    }
                }
                drop(handle);
            }
        }
    }

    impl Drop for NamedPipeConnection {
        fn drop(&mut self) {
            // Closing a non-reused server or client handle via `CloseHandle`
            // releases the kernel handle immediately while allowing the peer to
            // drain any already-written kernel-buffered reply frames without
            // deadlocking single-threaded callers.
            self.handle = None;
        }
    }

    struct OverlappedPipeStream<'a> {
        handle: &'a OwnedHandle,
        read_event: &'a OwnedEvent,
        write_event: &'a OwnedEvent,
    }

    impl Read for OverlappedPipeStream<'_> {
        fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
            if buf.is_empty() {
                return Ok(0);
            }
            self.read_event
                .reset()
                .map_err(|err| io::Error::other(err.to_string()))?;

            let to_read = buf.len().min(u32::MAX as usize) as u32;
            let mut bytes_read: u32 = 0;
            let mut overlapped = OVERLAPPED {
                hEvent: self.read_event.as_raw(),
                ..OVERLAPPED::default()
            };

            // SAFETY: `self.handle` is an open overlapped pipe handle, `buf` is
            // valid for `to_read` writable bytes, and `overlapped` remains live
            // until `GetOverlappedResult(..., TRUE)` finishes below.
            let ok = unsafe {
                ReadFile(
                    self.handle.as_raw(),
                    buf.as_mut_ptr().cast(),
                    to_read,
                    &mut bytes_read,
                    &mut overlapped,
                )
            };

            if ok != 0 {
                return Ok(bytes_read as usize);
            }

            // SAFETY: Reads calling thread's Win32 last-error code.
            let err_code = unsafe { GetLastError() };
            if err_code == ERROR_IO_PENDING as u32 {
                // SAFETY: Overlapped `ReadFile` is in flight on `self.handle`
                // using `overlapped` and `buf`, both still live on this stack.
                let done = unsafe {
                    GetOverlappedResult(self.handle.as_raw(), &mut overlapped, &mut bytes_read, 1)
                };
                if done != 0 {
                    return Ok(bytes_read as usize);
                }
                // SAFETY: Reads calling thread's Win32 last-error code.
                let res_err = unsafe { GetLastError() };
                if is_pipe_eof_error(res_err) {
                    return Ok(0);
                }
                return Err(io::Error::from_raw_os_error(res_err as i32));
            }

            if is_pipe_eof_error(err_code) {
                return Ok(0);
            }
            Err(io::Error::from_raw_os_error(err_code as i32))
        }
    }

    impl Write for OverlappedPipeStream<'_> {
        fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
            if buf.is_empty() {
                return Ok(0);
            }
            self.write_event
                .reset()
                .map_err(|err| io::Error::other(err.to_string()))?;

            let to_write = buf.len().min(u32::MAX as usize) as u32;
            let mut bytes_written: u32 = 0;
            let mut overlapped = OVERLAPPED {
                hEvent: self.write_event.as_raw(),
                ..OVERLAPPED::default()
            };

            // SAFETY: `self.handle` is an open overlapped pipe handle, `buf` is
            // valid for `to_write` readable bytes, and `overlapped` stays live
            // until `GetOverlappedResult(..., TRUE)` finishes below.
            let ok = unsafe {
                WriteFile(
                    self.handle.as_raw(),
                    buf.as_ptr().cast(),
                    to_write,
                    &mut bytes_written,
                    &mut overlapped,
                )
            };

            if ok != 0 {
                return Ok(bytes_written as usize);
            }

            // SAFETY: Reads calling thread's Win32 last-error code.
            let err_code = unsafe { GetLastError() };
            if err_code == ERROR_IO_PENDING as u32 {
                // SAFETY: Overlapped `WriteFile` is in flight on `self.handle`
                // using `overlapped` and `buf`, both still live on this stack.
                let done = unsafe {
                    GetOverlappedResult(
                        self.handle.as_raw(),
                        &mut overlapped,
                        &mut bytes_written,
                        1,
                    )
                };
                if done != 0 {
                    return Ok(bytes_written as usize);
                }
                // SAFETY: Reads calling thread's Win32 last-error code.
                let res_err = unsafe { GetLastError() };
                if is_pipe_closed_write_error(res_err) {
                    return Err(io::Error::new(
                        ErrorKind::BrokenPipe,
                        format!("pipe closed during write (error {res_err})"),
                    ));
                }
                return Err(io::Error::from_raw_os_error(res_err as i32));
            }

            if is_pipe_closed_write_error(err_code) {
                return Err(io::Error::new(
                    ErrorKind::BrokenPipe,
                    format!("pipe closed during write (error {err_code})"),
                ));
            }
            Err(io::Error::from_raw_os_error(err_code as i32))
        }

        fn flush(&mut self) -> io::Result<()> {
            // Overlapped `WriteFile` completes directly into the kernel pipe
            // buffer without user-space buffering; avoiding `FlushFileBuffers`
            // here prevents deadlocking when the peer drains asynchronously.
            Ok(())
        }
    }

    impl IpcConnection for NamedPipeConnection {
        fn send(&mut self, envelope: &IpcEnvelope) -> IpcResult<()> {
            let Some(ref handle) = self.handle else {
                return Err(IpcError::ConnectionClosed);
            };
            let mut stream = OverlappedPipeStream {
                handle,
                read_event: &self.read_event,
                write_event: &self.write_event,
            };
            match self.codec.write_envelope(&mut stream, envelope) {
                Ok(()) => Ok(()),
                Err(IpcError::Io(err)) if err.kind() == ErrorKind::BrokenPipe => {
                    Err(IpcError::ConnectionClosed)
                }
                Err(err) => Err(err),
            }
        }

        fn recv(&mut self) -> IpcResult<Option<IpcEnvelope>> {
            let Some(ref handle) = self.handle else {
                return Ok(None);
            };
            let mut stream = OverlappedPipeStream {
                handle,
                read_event: &self.read_event,
                write_event: &self.write_event,
            };
            self.codec.read_envelope_opt(&mut stream)
        }

        fn close(&mut self) -> IpcResult<()> {
            self.handle = None;
            Ok(())
        }
    }

    fn create_pipe_instance(
        wide_pipe_name: &[u16],
        config: &NamedPipeConfig,
        security: &SecurityDescriptor,
        first_instance: bool,
    ) -> Win32Result<OwnedHandle> {
        let mut open_mode = (PIPE_ACCESS_DUPLEX | FILE_FLAG_OVERLAPPED) as u32;
        if first_instance {
            open_mode |= FILE_FLAG_FIRST_PIPE_INSTANCE as u32;
        }
        let pipe_mode =
            (PIPE_TYPE_BYTE | PIPE_READMODE_BYTE | PIPE_WAIT | PIPE_REJECT_REMOTE_CLIENTS) as u32;

        let mut sec_attrs = security.as_security_attributes();

        // SAFETY: `wide_pipe_name` is a NUL-terminated UTF-16 local pipe path,
        // and `sec_attrs.lpSecurityDescriptor` borrows `security` for the duration
        // of `CreateNamedPipeW`.
        let raw = unsafe {
            CreateNamedPipeW(
                wide_pipe_name.as_ptr(),
                open_mode,
                pipe_mode,
                config.max_instances(),
                config.out_buffer_bytes(),
                config.in_buffer_bytes(),
                0,
                &mut sec_attrs,
            )
        };

        // SAFETY: `raw` was freshly created by `CreateNamedPipeW` and is owned by us.
        unsafe { OwnedHandle::from_raw(raw) }
            .ok_or_else(|| Win32Error::last_os_error("CreateNamedPipeW"))
    }

    fn cancel_and_drain_overlapped(handle: crate::bindings::HANDLE, overlapped: &mut OVERLAPPED) {
        let mut transferred: u32 = 0;
        // SAFETY: Cancels the specific in-flight overlapped request on `handle`
        // and blocks until the kernel relinquishes the `OVERLAPPED` pointer so it
        // is guaranteed safe to drop when the caller returns.
        unsafe {
            let _ = CancelIoEx(handle, overlapped);
            let _ = GetOverlappedResult(handle, overlapped, &mut transferred, 1);
        }
    }

    const fn is_pipe_eof_error(code: u32) -> bool {
        code == ERROR_BROKEN_PIPE as u32 || code == ERROR_PIPE_NOT_CONNECTED as u32
    }

    const fn is_pipe_closed_write_error(code: u32) -> bool {
        code == ERROR_BROKEN_PIPE as u32
            || code == ERROR_NO_DATA as u32
            || code == ERROR_PIPE_NOT_CONNECTED as u32
    }
}

#[cfg(windows)]
pub use win::{NamedPipeClient, NamedPipeConnection, NamedPipeServer, NamedPipeShutdownHandle};
