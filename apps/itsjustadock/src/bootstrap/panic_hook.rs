//! Panic hook, local-only panic backtrace writer, and LIFO Emergency Cleanup
//! Registry (`AGENTS.md` §5 Desktop Recovery Guarantee & `RESEARCH.md` line 181).
//!
//! Guarantees:
//! - Any subsystem (such as Desktop Zones hiding Explorer icons in `P2-01`) can
//!   register an idempotent emergency recovery closure that runs automatically
//!   in LIFO order on unhandled panics OR explicit graceful recovery.
//! - A failing recovery callback is isolated via `catch_unwind` so subsequent
//!   recovery callbacks still execute.
//! - Local panic reports (`panic-<epoch>.log`) are written strictly to the
//!   user's local logs directory — **100% Zero-Telemetry** (never auto-uploaded).

use std::backtrace::Backtrace;
use std::fs;
use std::io;
use std::panic::{self, AssertUnwindSafe};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, OnceLock};

use ijad_config::{MAX_CONFIG_FILE_BYTES, RuntimeStateConfig, read_bounded_utf8};
use jiff::Timestamp;

type CleanupFn = Box<dyn FnOnce() + Send + 'static>;

struct CleanupEntry {
    id: u64,
    name: &'static str,
    callback: CleanupFn,
}

/// Thread-safe LIFO registry of emergency recovery callbacks invoked on panic
/// or unexpected teardown.
#[derive(Default)]
pub struct EmergencyCleanupRegistry {
    next_id: AtomicU64,
    entries: Mutex<Vec<CleanupEntry>>,
}

impl EmergencyCleanupRegistry {
    /// Creates an empty isolated registry (useful for deterministic unit tests).
    #[must_use]
    pub fn new() -> Self {
        Self {
            next_id: AtomicU64::new(1),
            entries: Mutex::new(Vec::new()),
        }
    }

    /// Registers a named emergency cleanup callback and returns its token ID.
    pub fn register<F>(&self, name: &'static str, callback: F) -> u64
    where
        F: FnOnce() + Send + 'static,
    {
        let id = self.next_id.fetch_add(1, Ordering::Relaxed);
        let mut guard = self
            .entries
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        guard.push(CleanupEntry {
            id,
            name,
            callback: Box::new(callback),
        });
        id
    }

    /// Unregisters a previously registered callback by token ID (returns `true`
    /// if the callback was still pending and removed).
    pub fn unregister(&self, id: u64) -> bool {
        let mut guard = self
            .entries
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if let Some(pos) = guard.iter().position(|entry| entry.id == id) {
            guard.remove(pos);
            true
        } else {
            false
        }
    }

    /// Returns the number of currently registered emergency cleanup callbacks.
    #[must_use]
    pub fn pending_count(&self) -> usize {
        let guard = self
            .entries
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        guard.len()
    }

    /// Executes all registered emergency cleanup callbacks once in **LIFO**
    /// order, isolating any nested panic per callback so every remaining
    /// recovery step still executes.
    ///
    /// Returns the names of callbacks that completed without panicking.
    pub fn run_all(&self) -> Vec<&'static str> {
        let pending: Vec<CleanupEntry> = {
            let mut guard = self
                .entries
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            std::mem::take(&mut *guard)
        };

        let mut completed = Vec::with_capacity(pending.len());
        for entry in pending.into_iter().rev() {
            let res = panic::catch_unwind(AssertUnwindSafe(entry.callback));
            if res.is_ok() {
                completed.push(entry.name);
            }
        }
        completed
    }
}

/// RAII guard that automatically unregisters an emergency cleanup callback on
/// normal drop (when shutdown completed cleanly without panicking).
pub struct EmergencyCleanupGuard {
    registry: Arc<EmergencyCleanupRegistry>,
    id: u64,
    armed: bool,
}

impl EmergencyCleanupGuard {
    /// Registers `callback` on `registry` and returns an armed RAII guard.
    pub fn register<F>(
        registry: Arc<EmergencyCleanupRegistry>,
        name: &'static str,
        callback: F,
    ) -> Self
    where
        F: FnOnce() + Send + 'static,
    {
        let id = registry.register(name, callback);
        Self {
            registry,
            id,
            armed: true,
        }
    }

    /// Disarms the guard without unregistering (leaves callback registered for
    /// process exit / panic recovery).
    pub fn keep_registered(mut self) -> u64 {
        self.armed = false;
        self.id
    }
}

impl Drop for EmergencyCleanupGuard {
    fn drop(&mut self) {
        if self.armed {
            self.armed = false;
            let _ = self.registry.unregister(self.id);
        }
    }
}

static GLOBAL_CLEANUP_REGISTRY: OnceLock<Arc<EmergencyCleanupRegistry>> = OnceLock::new();

/// Returns the process-global [`EmergencyCleanupRegistry`] used by the Core
/// Runner panic hook and module shutdown paths.
#[must_use]
pub fn global_cleanup_registry() -> Arc<EmergencyCleanupRegistry> {
    Arc::clone(GLOBAL_CLEANUP_REGISTRY.get_or_init(|| Arc::new(EmergencyCleanupRegistry::new())))
}

/// Inspects `runtime_state_path` (`runtime_state.toml`) and returns `true` if
/// Explorer's native desktop icons are still flagged as hidden by `ItsJustADock`
/// (`explorer_icons_hidden_by_app == true`).
#[must_use]
pub fn runtime_state_needs_explorer_recovery(runtime_state_path: &Path) -> bool {
    let Ok(raw) = read_bounded_utf8(runtime_state_path, MAX_CONFIG_FILE_BYTES) else {
        return false;
    };
    toml::from_str::<RuntimeStateConfig>(&raw)
        .map(|state| state.explorer_icons_hidden_by_app)
        .unwrap_or(false)
}

/// Formats and writes a local-only panic diagnostic report to
/// `<log_dir>/panic-<epoch_secs>.log` (100% Zero-Telemetry; never uploaded).
pub fn write_local_panic_report(
    log_dir: &Path,
    thread_name: &str,
    location: &str,
    payload: &str,
    backtrace: &str,
    recovered_callbacks: &[&str],
) -> io::Result<PathBuf> {
    fs::create_dir_all(log_dir)?;
    let now = Timestamp::now();
    let secs = now.as_second();
    let nanos = now.subsec_nanosecond();
    let report_path = log_dir.join(format!("panic-{secs}-{nanos:09}.log"));

    let mut body = String::with_capacity(512 + backtrace.len());
    body.push_str("ItsJustADock Local Panic Report (Zero-Telemetry — Never Auto-Uploaded)\n");
    body.push_str(&format!("version: {}\n", env!("CARGO_PKG_VERSION")));
    body.push_str(&format!("timestamp_utc: {now}\n"));
    body.push_str(&format!("thread: {thread_name}\n"));
    body.push_str(&format!("location: {location}\n"));
    body.push_str(&format!("message: {payload}\n"));
    body.push_str(&format!(
        "emergency_cleanup_executed: [{}]\n",
        recovered_callbacks.join(", ")
    ));
    body.push_str("\nbacktrace:\n");
    body.push_str(backtrace);
    body.push('\n');

    fs::write(&report_path, body.as_bytes())?;
    Ok(report_path)
}

/// Installs the Core Runner global panic hook that:
/// 1. Executes all callbacks registered in [`global_cleanup_registry`] in LIFO order.
/// 2. Checks `runtime_state_path` for `explorer_icons_hidden_by_app == true` and
///    invokes `explorer_fallback` if still flagged.
/// 3. Writes a local-only panic + backtrace report into `log_dir`.
/// 4. Delegates to the previous panic hook for stderr/debugger diagnostics.
pub fn install_panic_hook(
    log_dir: PathBuf,
    runtime_state_path: PathBuf,
    explorer_fallback: Option<Box<dyn Fn() + Send + Sync + 'static>>,
) {
    let registry = global_cleanup_registry();
    let previous = panic::take_hook();

    panic::set_hook(Box::new(move |info| {
        let recovered = registry.run_all();

        if runtime_state_needs_explorer_recovery(&runtime_state_path)
            && let Some(ref restore) = explorer_fallback
        {
            let _ = panic::catch_unwind(AssertUnwindSafe(restore));
        }

        let thread_name = std::thread::current()
            .name()
            .unwrap_or("<unnamed>")
            .to_owned();
        let location = info.location().map_or_else(
            || "<unknown>".to_owned(),
            |loc| format!("{}:{}:{}", loc.file(), loc.line(), loc.column()),
        );
        let payload = panic_payload_as_str(info.payload());
        let bt = Backtrace::force_capture().to_string();

        let _ =
            write_local_panic_report(&log_dir, &thread_name, &location, &payload, &bt, &recovered);

        previous(info);
    }));
}

fn panic_payload_as_str(payload: &(dyn std::any::Any + Send)) -> String {
    if let Some(s) = payload.downcast_ref::<&str>() {
        (*s).to_owned()
    } else if let Some(s) = payload.downcast_ref::<String>() {
        s.clone()
    } else {
        "<non-string panic payload>".to_owned()
    }
}
