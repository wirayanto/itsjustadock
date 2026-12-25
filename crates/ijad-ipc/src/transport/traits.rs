//! Transport-agnostic hexagonal IPC client, server, connection, and message
//! dispatcher traits (`docs/TECHNICAL_DESIGN.md` §3 & §8).
//!
//! Concrete Windows Named Pipe SDDL adapters live in `ijad-win32` (Layer 4);
//! pure in-memory loopback implementations live in [`crate::transport::memory`]
//! for deterministic cross-platform tests.

use crate::error::IpcResult;
use crate::protocol::envelope::IpcEnvelope;

/// Bidirectional framed IPC session exchanging validated [`IpcEnvelope`] messages.
pub trait IpcConnection: Send {
    /// Sends a single framed [`IpcEnvelope`] to the connected peer.
    fn send(&mut self, envelope: &IpcEnvelope) -> IpcResult<()>;

    /// Receives the next framed [`IpcEnvelope`] from the connected peer.
    ///
    /// Returns `Ok(None)` when the peer closes the connection cleanly at a
    /// frame boundary.
    fn recv(&mut self) -> IpcResult<Option<IpcEnvelope>>;

    /// Closes this side of the connection cleanly.
    fn close(&mut self) -> IpcResult<()>;
}

/// Client connector dialing a Core Runner IPC endpoint (e.g., Named Pipe path).
pub trait IpcClient: Send + Sync {
    /// Concrete bidirectional connection produced upon dialing.
    type Connection: IpcConnection;

    /// Connects to `endpoint` (e.g., `\\.\pipe\itsjustadock-<user-sid>-v1`).
    fn connect(&self, endpoint: &str) -> IpcResult<Self::Connection>;
}

/// Server listener accepting incoming IPC peer sessions.
pub trait IpcServer: Send {
    /// Concrete bidirectional connection returned per accepted peer.
    type Connection: IpcConnection;

    /// Returns the bound endpoint identifier (e.g. Named Pipe path).
    fn endpoint(&self) -> &str;

    /// Accepts the next incoming peer connection.
    ///
    /// Returns `Ok(None)` once the server has been shut down cleanly.
    fn accept(&mut self) -> IpcResult<Option<Self::Connection>>;

    /// Shuts down the listener so no further connections are accepted.
    fn shutdown(&mut self) -> IpcResult<()>;
}

/// Application-level message handler invoked by a server session loop.
pub trait IpcHandler {
    /// Handles a validated incoming [`IpcEnvelope`] and returns zero or more
    /// response envelopes to send back on the same connection.
    fn handle_message(&mut self, envelope: IpcEnvelope) -> IpcResult<Vec<IpcEnvelope>>;

    /// Invoked once when the peer disconnects (cleanly or due to a transport
    /// error), guaranteeing cleanup such as reverting uncommitted `PreviewPatch`
    /// state when the Settings UI closes.
    fn on_disconnect(&mut self) {}
}

/// Drives a single accepted [`IpcConnection`] until clean EOF or error,
/// guaranteeing [`IpcHandler::on_disconnect`] runs on exit.
///
/// Returns the total number of incoming envelopes handled before disconnect.
pub fn serve_connection<C, H>(connection: &mut C, handler: &mut H) -> IpcResult<usize>
where
    C: IpcConnection,
    H: IpcHandler,
{
    let mut handled = 0usize;
    let result = 'session: loop {
        match connection.recv() {
            Ok(Some(envelope)) => {
                let responses = match handler.handle_message(envelope) {
                    Ok(replies) => replies,
                    Err(err) => break Err(err),
                };
                handled += 1;
                for reply in &responses {
                    if let Err(err) = connection.send(reply) {
                        break 'session Err(err);
                    }
                }
            }
            Ok(None) => break Ok(handled),
            Err(err) => break Err(err),
        }
    };
    handler.on_disconnect();
    result
}
