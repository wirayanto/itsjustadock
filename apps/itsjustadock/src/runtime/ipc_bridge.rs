//! Background MTA -> UI STA wakeup bridge for SDDL Named Pipe IPC sessions and
//! `notify` configuration file watching (`TECHNICAL_DESIGN.md` §3).
//!
//! Zero Tokio on the UI thread: lightweight standard OS threads block at 0.0%
//! idle CPU, forward typed [`RunnerWakeEvent`]s over `std::sync::mpsc`, and
//! signal `PostMessageW(WM_APP_WAKE)` via [`ijad_win32::CoreHostWakeHandle`].

use std::sync::mpsc;

use ijad_config::WatchEvent;
use ijad_ipc::IpcEnvelope;

/// Message pushed by background MTA workers onto the Core Runner UI STA queue.
#[derive(Debug)]
pub enum RunnerWakeEvent {
    /// Incoming IPC request from Settings UI, Shell Extension, or 2nd instance CLI.
    IpcRequest {
        /// Unique per-connection session identifier (tracks PreviewPatch ownership).
        session_id: u64,
        /// Decoded and validated `protocol_version = 1` envelope.
        envelope: Box<IpcEnvelope>,
        /// Oneshot channel delivering Core Runner reply envelopes back to the pipe worker.
        reply_tx: mpsc::SyncSender<Vec<IpcEnvelope>>,
    },
    /// A Named Pipe peer session closed (triggers automatic PreviewPatch revert if owned).
    IpcSessionClosed {
        /// Disconnected session identifier.
        session_id: u64,
    },
    /// Debounced external configuration file change from `ijad-config::ConfigWatcher`.
    ConfigWatch(WatchEvent),
}

#[cfg(windows)]
mod win {
    use std::sync::atomic::{AtomicU64, Ordering};
    use std::sync::mpsc::{self, Sender};
    use std::thread::{self, JoinHandle};

    use ijad_ipc::{IpcConnection, IpcEnvelope, IpcError, IpcServer};
    use ijad_win32::{
        CoreHostWakeHandle, NamedPipeConfig, NamedPipeConnection, NamedPipeServer,
        NamedPipeShutdownHandle, Win32Result,
    };
    use tracing::{debug, warn};

    use super::RunnerWakeEvent;

    static NEXT_SESSION_ID: AtomicU64 = AtomicU64::new(1);

    /// RAII handle owning the SDDL Named Pipe accept thread. Dropping requests
    /// immediate shutdown and joins the accept thread cleanly.
    pub struct IpcBridgeServer {
        shutdown: NamedPipeShutdownHandle,
        accept_thread: Option<JoinHandle<()>>,
        pipe_name: String,
    }

    impl IpcBridgeServer {
        /// Binds `NamedPipeServer` with `config` and spawns a lightweight MTA
        /// accept loop that forwards envelopes to `wake_tx` and wakes the STA
        /// loop via `wake_handle`.
        pub fn start(
            config: NamedPipeConfig,
            wake_tx: Sender<RunnerWakeEvent>,
            wake_handle: CoreHostWakeHandle,
        ) -> Win32Result<Self> {
            let pipe_name = config.pipe_name().to_owned();
            let server = NamedPipeServer::bind(config)?;
            let shutdown = server.shutdown_handle();

            let accept_thread = thread::Builder::new()
                .name("ijad-ipc-accept".to_owned())
                .spawn(move || run_accept_loop(server, wake_tx, wake_handle))
                .map_err(|err| ijad_win32::Win32Error::InvalidParameter {
                    name: "ipc_accept_thread",
                    reason: format!("failed to spawn IPC accept thread: {err}"),
                })?;

            Ok(Self {
                shutdown,
                accept_thread: Some(accept_thread),
                pipe_name,
            })
        }

        /// Returns the bound Windows Named Pipe path.
        #[must_use]
        pub fn pipe_name(&self) -> &str {
            &self.pipe_name
        }

        /// Signals the accept loop to stop immediately.
        pub fn request_shutdown(&self) {
            let _ = self.shutdown.shutdown();
        }
    }

    impl Drop for IpcBridgeServer {
        fn drop(&mut self) {
            let _ = self.shutdown.shutdown();
            if let Some(handle) = self.accept_thread.take() {
                let _ = handle.join();
            }
        }
    }

    fn run_accept_loop(
        mut server: NamedPipeServer,
        wake_tx: Sender<RunnerWakeEvent>,
        wake_handle: CoreHostWakeHandle,
    ) {
        let mut client_handles: Vec<JoinHandle<()>> = Vec::new();

        loop {
            match server.accept() {
                Ok(Some(conn)) => {
                    let session_id = NEXT_SESSION_ID.fetch_add(1, Ordering::Relaxed);
                    let tx = wake_tx.clone();
                    let wake = wake_handle.clone();
                    // Prune finished session threads before spawning a new one.
                    client_handles.retain(|h| !h.is_finished());
                    if let Ok(handle) = thread::Builder::new()
                        .name(format!("ijad-ipc-peer-{session_id}"))
                        .spawn(move || run_peer_session(session_id, conn, tx, wake))
                    {
                        client_handles.push(handle);
                    }
                }
                Ok(None) | Err(IpcError::ConnectionClosed) => break,
                Err(err) => {
                    if !wake_handle.is_alive() {
                        break;
                    }
                    warn!(error = %err, "Named Pipe accept failed");
                }
            }
        }

        for handle in client_handles {
            let _ = handle.join();
        }
    }

    fn run_peer_session(
        session_id: u64,
        mut conn: NamedPipeConnection,
        wake_tx: Sender<RunnerWakeEvent>,
        wake_handle: CoreHostWakeHandle,
    ) {
        debug!(session_id, "IPC peer connected");
        loop {
            match conn.recv() {
                Ok(Some(envelope)) => {
                    let (reply_tx, reply_rx) = mpsc::sync_channel::<Vec<IpcEnvelope>>(1);
                    if wake_tx
                        .send(RunnerWakeEvent::IpcRequest {
                            session_id,
                            envelope: Box::new(envelope),
                            reply_tx,
                        })
                        .is_err()
                    {
                        break;
                    }
                    let _ = wake_handle.wake();

                    match reply_rx.recv() {
                        Ok(replies) => {
                            for reply in replies {
                                if let Err(err) = conn.send(&reply) {
                                    debug!(session_id, error = %err, "failed sending IPC reply");
                                    break;
                                }
                            }
                        }
                        Err(_) => break,
                    }
                }
                Ok(None) | Err(IpcError::ConnectionClosed) => break,
                Err(err) => {
                    warn!(session_id, error = %err, "IPC peer framing/protocol error");
                    break;
                }
            }
        }

        let _ = wake_tx.send(RunnerWakeEvent::IpcSessionClosed { session_id });
        let _ = wake_handle.wake();
        debug!(session_id, "IPC peer disconnected");
    }
}

#[cfg(windows)]
pub use win::IpcBridgeServer;
