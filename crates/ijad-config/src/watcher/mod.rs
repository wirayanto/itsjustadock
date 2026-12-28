//! Cross-platform `notify 9.0` configuration watcher with pure-Rust trailing
//! debounce (`120 ms`) and BLAKE3 self-write suppression (`TECHNICAL_DESIGN.md`
//! Section 7.3).
//!
//! Runs on a dedicated lightweight background `std::thread` (zero Tokio on UI
//! thread) that blocks cleanly with `0.0%` idle CPU while no filesystem events
//! are pending and tears down deterministically on [`Drop`].

pub mod debounce;

use std::fs;
use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use notify::{Event, EventKind, RecommendedWatcher, RecursiveMode, Watcher};

use crate::error::{ConfigError, ConfigResult};
use crate::schema::{ConfigFileKind, ConfigPaths, MAX_CONFIG_FILE_BYTES};
use crate::storage::atomic::{is_scratch_or_backup_file, read_bounded_utf8};
use crate::storage::hash_tracker::WriteHashTracker;
pub use debounce::{DEFAULT_DEBOUNCE_MS, DebounceEngine};

/// High-level debounced notification emitted by [`ConfigWatcher`] exclusively
/// for genuine external configuration updates (self-writes are filtered out via
/// BLAKE3 digest comparison).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WatchEvent {
    /// A tracked configuration file was externally created or modified with a
    /// content hash differing from our last self-write.
    ExternalChange {
        /// Classified configuration file kind.
        kind: ConfigFileKind,
        /// Full path to the modified file.
        path: PathBuf,
        /// BLAKE3 hash of the observed file bytes on disk.
        hash: blake3::Hash,
    },
    /// A tracked configuration file was deleted from disk.
    Removed {
        /// Classified configuration file kind.
        kind: ConfigFileKind,
        /// Full path to the removed file.
        path: PathBuf,
    },
    /// Non-fatal OS watcher error (e.g., temporary permission or queue drop).
    Error(String),
}

enum WorkerSignal {
    Notify(Result<Event, notify::Error>),
    Shutdown,
}

/// RAII handle owning a `notify 9.0` watcher and its background debounce thread.
///
/// Dropping `ConfigWatcher` stops OS watching, wakes the background thread, and
/// joins it cleanly so zero threads or handles leak.
pub struct ConfigWatcher {
    _watcher: RecommendedWatcher,
    control_tx: Sender<WorkerSignal>,
    event_rx: Receiver<WatchEvent>,
    worker: Option<JoinHandle<()>>,
}

impl ConfigWatcher {
    /// Starts watching `paths.sync_root` recursively with the default `120 ms`
    /// debounce window, filtering out self-writes tracked by `hash_tracker`.
    pub fn start(paths: ConfigPaths, hash_tracker: WriteHashTracker) -> ConfigResult<Self> {
        Self::start_with_debounce(
            paths,
            hash_tracker,
            Duration::from_millis(DEFAULT_DEBOUNCE_MS),
        )
    }

    /// Starts watching `paths.sync_root` recursively with a custom `debounce`
    /// window. Creates `sync_root` and `machines/` if they do not exist yet.
    pub fn start_with_debounce(
        paths: ConfigPaths,
        hash_tracker: WriteHashTracker,
        debounce: Duration,
    ) -> ConfigResult<Self> {
        Self::start_with_wakeup(paths, hash_tracker, debounce, || {})
    }

    /// Starts watching `paths.sync_root` recursively and invokes `on_wakeup`
    /// on the watcher thread immediately after queuing each debounced
    /// [`WatchEvent`], enabling 0.0% idle CPU Win32 `PostMessageW` wakeups
    /// without an extra forwarding thread.
    pub fn start_with_wakeup<F>(
        paths: ConfigPaths,
        hash_tracker: WriteHashTracker,
        debounce: Duration,
        on_wakeup: F,
    ) -> ConfigResult<Self>
    where
        F: Fn() + Send + 'static,
    {
        fs::create_dir_all(&paths.sync_root).map_err(|source| ConfigError::Io {
            path: paths.sync_root.clone(),
            operation: "create_dir_all",
            source,
        })?;
        fs::create_dir_all(&paths.machines_dir).map_err(|source| ConfigError::Io {
            path: paths.machines_dir.clone(),
            operation: "create_dir_all",
            source,
        })?;

        let (raw_tx, raw_rx) = mpsc::channel::<WorkerSignal>();
        let (event_tx, event_rx) = mpsc::channel::<WatchEvent>();

        let callback_tx = raw_tx.clone();
        let mut watcher = notify::recommended_watcher(move |res: Result<Event, notify::Error>| {
            let _ = callback_tx.send(WorkerSignal::Notify(res));
        })
        .map_err(|err| ConfigError::Watcher(err.to_string()))?;

        watcher
            .watch(&paths.sync_root, RecursiveMode::Recursive)
            .map_err(|err| ConfigError::Watcher(err.to_string()))?;

        let worker = thread::Builder::new()
            .name("ijad-config-watcher".to_owned())
            .spawn(move || {
                run_debounce_loop(paths, hash_tracker, debounce, raw_rx, event_tx, on_wakeup);
            })
            .map_err(|err| {
                ConfigError::Watcher(format!("failed to spawn watcher thread: {err}"))
            })?;

        Ok(Self {
            _watcher: watcher,
            control_tx: raw_tx,
            event_rx,
            worker: Some(worker),
        })
    }

    /// Returns a reference to the receiving channel of debounced [`WatchEvent`]s.
    #[must_use]
    pub fn receiver(&self) -> &Receiver<WatchEvent> {
        &self.event_rx
    }

    /// Non-blocking attempt to read the next debounced [`WatchEvent`].
    #[must_use]
    pub fn try_recv(&self) -> Option<WatchEvent> {
        self.event_rx.try_recv().ok()
    }

    /// Waits up to `timeout` for the next debounced [`WatchEvent`].
    #[must_use]
    pub fn recv_timeout(&self, timeout: Duration) -> Option<WatchEvent> {
        self.event_rx.recv_timeout(timeout).ok()
    }
}

impl Drop for ConfigWatcher {
    fn drop(&mut self) {
        let _ = self.control_tx.send(WorkerSignal::Shutdown);
        if let Some(handle) = self.worker.take() {
            let _ = handle.join();
        }
    }
}

fn run_debounce_loop<F>(
    paths: ConfigPaths,
    hash_tracker: WriteHashTracker,
    debounce: Duration,
    raw_rx: Receiver<WorkerSignal>,
    event_tx: Sender<WatchEvent>,
    on_wakeup: F,
) where
    F: Fn(),
{
    let mut engine = DebounceEngine::new(debounce);

    loop {
        let now = Instant::now();
        let signal = match engine.time_until_next_ready(now) {
            None => match raw_rx.recv() {
                Ok(sig) => Some(sig),
                Err(_) => break,
            },
            Some(wait) => match raw_rx.recv_timeout(wait) {
                Ok(sig) => Some(sig),
                Err(RecvTimeoutError::Timeout) => None,
                Err(RecvTimeoutError::Disconnected) => break,
            },
        };

        if let Some(sig) = signal {
            match sig {
                WorkerSignal::Shutdown => break,
                WorkerSignal::Notify(Ok(event)) => {
                    if is_relevant_event_kind(&event.kind) {
                        let observed_at = Instant::now();
                        for path in event.paths {
                            if !is_scratch_or_backup_file(&path)
                                && paths.classify_path(&path).is_some()
                            {
                                engine.record(path, observed_at);
                            }
                        }
                    }
                }
                WorkerSignal::Notify(Err(err)) => {
                    if event_tx.send(WatchEvent::Error(err.to_string())).is_err() {
                        break;
                    }
                    on_wakeup();
                }
            }
        }

        let ready_paths = engine.drain_ready(Instant::now());
        for path in ready_paths {
            let Some(kind) = paths.classify_path(&path) else {
                continue;
            };

            if !path.is_file() {
                if event_tx.send(WatchEvent::Removed { kind, path }).is_err() {
                    return;
                }
                on_wakeup();
                continue;
            }

            let Ok(text) = read_bounded_utf8(&path, MAX_CONFIG_FILE_BYTES) else {
                // Still emit external change so `ConfigStore::reload_kind` surfaces
                // a structured diagnostic (e.g., invalid UTF-8 or file too large).
                let fallback_hash = fs::read(&path)
                    .map(|b| WriteHashTracker::compute_hash(&b))
                    .unwrap_or_else(|_| WriteHashTracker::compute_hash(&[]));
                if hash_tracker.is_self_write_hash(&path, fallback_hash) {
                    continue;
                }
                if event_tx
                    .send(WatchEvent::ExternalChange {
                        kind,
                        path,
                        hash: fallback_hash,
                    })
                    .is_err()
                {
                    return;
                }
                on_wakeup();
                continue;
            };

            let hash = WriteHashTracker::compute_hash(text.as_bytes());
            if hash_tracker.is_self_write_hash(&path, hash) {
                // Self-write suppression: zero reload loop!
                continue;
            }

            if event_tx
                .send(WatchEvent::ExternalChange { kind, path, hash })
                .is_err()
            {
                return;
            }
            on_wakeup();
        }
    }
}

fn is_relevant_event_kind(kind: &EventKind) -> bool {
    matches!(
        kind,
        EventKind::Create(_) | EventKind::Modify(_) | EventKind::Remove(_) | EventKind::Any
    )
}
