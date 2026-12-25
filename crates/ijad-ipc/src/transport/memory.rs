//! Pure-Rust, `#![forbid(unsafe_code)]` in-memory full-duplex framed IPC
//! transport for deterministic unit and integration testing across Linux and
//! Windows (`x64` & `ARM64`).
//!
//! Uses the real [`FrameCodec`] wire encoding over synchronized byte buffers so
//! transport tests verify framing, partial reads, clean EOF, and disconnect hooks.

use std::collections::VecDeque;
use std::io::{self, Read, Write};
use std::sync::{Arc, Condvar, Mutex};

use crate::codec::frame::FrameCodec;
use crate::error::{IpcError, IpcResult};
use crate::protocol::envelope::IpcEnvelope;
use crate::transport::traits::{IpcClient, IpcConnection, IpcServer};

#[derive(Debug, Default)]
struct PipeBufferState {
    bytes: VecDeque<u8>,
    writer_closed: bool,
    reader_closed: bool,
}

#[derive(Debug, Default)]
struct PipeChannel {
    state: Mutex<PipeBufferState>,
    changed: Condvar,
}

impl PipeChannel {
    fn new() -> Arc<Self> {
        Arc::new(Self::default())
    }

    fn write_bytes(&self, data: &[u8]) -> io::Result<()> {
        let mut guard = self
            .state
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if guard.reader_closed || guard.writer_closed {
            return Err(io::Error::new(
                io::ErrorKind::BrokenPipe,
                "in-memory IPC pipe closed",
            ));
        }
        guard.bytes.extend(data);
        self.changed.notify_all();
        Ok(())
    }

    fn read_bytes(&self, out: &mut [u8]) -> io::Result<usize> {
        if out.is_empty() {
            return Ok(0);
        }
        let mut guard = self
            .state
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        while guard.bytes.is_empty() && !guard.writer_closed {
            guard = self
                .changed
                .wait(guard)
                .unwrap_or_else(std::sync::PoisonError::into_inner);
        }
        if guard.bytes.is_empty() {
            return Ok(0);
        }
        let count = out.len().min(guard.bytes.len());
        for slot in out.iter_mut().take(count) {
            if let Some(byte) = guard.bytes.pop_front() {
                *slot = byte;
            }
        }
        Ok(count)
    }

    fn close_writer(&self) {
        let mut guard = self
            .state
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        guard.writer_closed = true;
        self.changed.notify_all();
    }

    fn close_reader(&self) {
        let mut guard = self
            .state
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        guard.reader_closed = true;
        self.changed.notify_all();
    }
}

struct ChannelReader<'a> {
    channel: &'a PipeChannel,
}

impl Read for ChannelReader<'_> {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        self.channel.read_bytes(buf)
    }
}

struct ChannelWriter<'a> {
    channel: &'a PipeChannel,
}

impl Write for ChannelWriter<'_> {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        self.channel.write_bytes(buf)?;
        Ok(buf.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

/// Bidirectional in-memory IPC connection backed by two synchronized byte streams.
#[derive(Debug)]
pub struct InMemoryIpcConnection {
    tx: Arc<PipeChannel>,
    rx: Arc<PipeChannel>,
    codec: FrameCodec,
}

impl InMemoryIpcConnection {
    /// Creates a connected `(client, server)` pair using the default 1 MiB [`FrameCodec`].
    #[must_use]
    pub fn pair() -> (Self, Self) {
        Self::pair_with_codec(FrameCodec::new())
    }

    /// Creates a connected `(client, server)` pair using a custom [`FrameCodec`].
    #[must_use]
    pub fn pair_with_codec(codec: FrameCodec) -> (Self, Self) {
        let a_to_b = PipeChannel::new();
        let b_to_a = PipeChannel::new();
        let side_a = Self {
            tx: Arc::clone(&a_to_b),
            rx: Arc::clone(&b_to_a),
            codec,
        };
        let side_b = Self {
            tx: b_to_a,
            rx: a_to_b,
            codec,
        };
        (side_a, side_b)
    }

    /// Injects raw wire bytes directly onto the outgoing byte stream (useful for
    /// testing malformed frames, partial frames, or hostile headers over a real
    /// [`IpcConnection`]).
    pub fn write_raw_bytes(&mut self, bytes: &[u8]) -> IpcResult<()> {
        self.tx.write_bytes(bytes).map_err(map_broken_pipe)
    }
}

impl Drop for InMemoryIpcConnection {
    fn drop(&mut self) {
        self.tx.close_writer();
        self.rx.close_reader();
    }
}

impl IpcConnection for InMemoryIpcConnection {
    fn send(&mut self, envelope: &IpcEnvelope) -> IpcResult<()> {
        let mut writer = ChannelWriter { channel: &self.tx };
        self.codec
            .write_envelope(&mut writer, envelope)
            .map_err(map_ipc_broken_pipe)
    }

    fn recv(&mut self) -> IpcResult<Option<IpcEnvelope>> {
        let mut reader = ChannelReader { channel: &self.rx };
        self.codec.read_envelope_opt(&mut reader)
    }

    fn close(&mut self) -> IpcResult<()> {
        self.tx.close_writer();
        self.rx.close_reader();
        Ok(())
    }
}

#[derive(Debug, Default)]
struct ListenerState {
    pending: VecDeque<InMemoryIpcConnection>,
    closed: bool,
}

#[derive(Debug)]
struct SharedListener {
    endpoint: String,
    codec: FrameCodec,
    state: Mutex<ListenerState>,
    changed: Condvar,
}

/// Pure-Rust in-memory [`IpcServer`] accepting connections from [`InMemoryIpcClient`].
#[derive(Debug)]
pub struct InMemoryIpcServer {
    shared: Arc<SharedListener>,
}

/// Pure-Rust in-memory [`IpcClient`] dialing an [`InMemoryIpcServer`].
#[derive(Debug, Clone)]
pub struct InMemoryIpcClient {
    shared: Arc<SharedListener>,
}

impl InMemoryIpcServer {
    /// Binds a new in-memory IPC server at `endpoint` with the default 1 MiB codec.
    #[must_use]
    pub fn bind(endpoint: impl Into<String>) -> Self {
        Self::bind_with_codec(endpoint, FrameCodec::new())
    }

    /// Binds a new in-memory IPC server with a custom [`FrameCodec`].
    #[must_use]
    pub fn bind_with_codec(endpoint: impl Into<String>, codec: FrameCodec) -> Self {
        Self {
            shared: Arc::new(SharedListener {
                endpoint: endpoint.into(),
                codec,
                state: Mutex::new(ListenerState::default()),
                changed: Condvar::new(),
            }),
        }
    }

    /// Creates a cloneable [`InMemoryIpcClient`] bound to this server's virtual namespace.
    #[must_use]
    pub fn client(&self) -> InMemoryIpcClient {
        InMemoryIpcClient {
            shared: Arc::clone(&self.shared),
        }
    }
}

impl Drop for InMemoryIpcServer {
    fn drop(&mut self) {
        let mut guard = self
            .shared
            .state
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        guard.closed = true;
        self.shared.changed.notify_all();
    }
}

impl IpcServer for InMemoryIpcServer {
    type Connection = InMemoryIpcConnection;

    fn endpoint(&self) -> &str {
        &self.shared.endpoint
    }

    fn accept(&mut self) -> IpcResult<Option<Self::Connection>> {
        let mut guard = self
            .shared
            .state
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        while guard.pending.is_empty() && !guard.closed {
            guard = self
                .shared
                .changed
                .wait(guard)
                .unwrap_or_else(std::sync::PoisonError::into_inner);
        }
        Ok(guard.pending.pop_front())
    }

    fn shutdown(&mut self) -> IpcResult<()> {
        let mut guard = self
            .shared
            .state
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        guard.closed = true;
        self.shared.changed.notify_all();
        Ok(())
    }
}

impl IpcClient for InMemoryIpcClient {
    type Connection = InMemoryIpcConnection;

    fn connect(&self, endpoint: &str) -> IpcResult<Self::Connection> {
        if endpoint != self.shared.endpoint {
            return Err(IpcError::InvalidEndpoint {
                endpoint: endpoint.to_owned(),
                reason: format!("no in-memory server listening at `{endpoint}`"),
            });
        }
        let mut guard = self
            .shared
            .state
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if guard.closed {
            return Err(IpcError::ConnectionClosed);
        }
        let (client_conn, server_conn) = InMemoryIpcConnection::pair_with_codec(self.shared.codec);
        guard.pending.push_back(server_conn);
        self.shared.changed.notify_all();
        Ok(client_conn)
    }
}

fn map_broken_pipe(err: io::Error) -> IpcError {
    if err.kind() == io::ErrorKind::BrokenPipe {
        IpcError::ConnectionClosed
    } else {
        IpcError::Io(err)
    }
}

fn map_ipc_broken_pipe(err: IpcError) -> IpcError {
    match err {
        IpcError::Io(io_err) => map_broken_pipe(io_err),
        other => other,
    }
}
