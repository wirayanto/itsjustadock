//! Local rolling `tracing` + `tracing-appender` logging initialization
//! (`RESEARCH.md` line 180: capped at 5 rotated local log files, non-blocking
//! worker so the STA UI thread never blocks on disk I/O, zero telemetry).

use std::fs;
use std::path::{Path, PathBuf};

use thiserror::Error;
use tracing::level_filters::LevelFilter;
use tracing_appender::non_blocking::WorkerGuard;
use tracing_appender::rolling::{RollingFileAppender, Rotation};

/// Maximum number of rotated daily log files retained in `<local_dir>/logs/`.
pub const MAX_ROTATED_LOG_FILES: usize = 5;

/// Filename prefix for rotated Core Runner logs (`itsjustadock.YYYY-MM-DD.log`).
pub const LOG_FILE_PREFIX: &str = "itsjustadock";

/// Filename suffix for rotated Core Runner logs.
pub const LOG_FILE_SUFFIX: &str = "log";

/// Errors returned while preparing local rolling log storage.
#[derive(Debug, Error)]
pub enum LoggingError {
    /// Failed to create the local log directory.
    #[error("failed to create log directory `{path}`: {source}")]
    CreateDir {
        /// Target log directory.
        path: PathBuf,
        /// Underlying OS I/O error.
        source: std::io::Error,
    },
    /// Failed to initialize `tracing_appender::rolling::RollingFileAppender`.
    #[error("failed to initialize rolling file appender in `{path}`: {detail}")]
    RollingInit {
        /// Target log directory.
        path: PathBuf,
        /// Formatter/builder error detail.
        detail: String,
    },
}

/// RAII guard owning the non-blocking log writer thread; dropping flushes all
/// pending buffered log records cleanly to disk.
pub struct LoggingGuard {
    _worker_guard: WorkerGuard,
    log_dir: PathBuf,
    installed_global: bool,
}

impl core::fmt::Debug for LoggingGuard {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.debug_struct("LoggingGuard")
            .field("log_dir", &self.log_dir)
            .field("installed_global", &self.installed_global)
            .finish()
    }
}

impl LoggingGuard {
    /// Returns the directory containing rotated local log files.
    #[must_use]
    pub fn log_dir(&self) -> &Path {
        &self.log_dir
    }

    /// Returns `true` if this call installed the process-global `tracing`
    /// subscriber (returns `false` harmlessly if a subscriber was already set).
    #[must_use]
    pub const fn installed_global(&self) -> bool {
        self.installed_global
    }
}

/// Builds a daily rolling file appender capped at [`MAX_ROTATED_LOG_FILES`]
/// files inside `log_dir`.
pub fn build_rolling_appender(log_dir: &Path) -> Result<RollingFileAppender, LoggingError> {
    fs::create_dir_all(log_dir).map_err(|source| LoggingError::CreateDir {
        path: log_dir.to_path_buf(),
        source,
    })?;

    RollingFileAppender::builder()
        .rotation(Rotation::DAILY)
        .filename_prefix(LOG_FILE_PREFIX)
        .filename_suffix(LOG_FILE_SUFFIX)
        .max_log_files(MAX_ROTATED_LOG_FILES)
        .build(log_dir)
        .map_err(|err| LoggingError::RollingInit {
            path: log_dir.to_path_buf(),
            detail: err.to_string(),
        })
}

/// Initializes the local rolling `tracing` subscriber using a non-blocking
/// background writer thread so the Win32 STA UI thread never blocks on disk I/O.
///
/// Safe to invoke in tests: if a global subscriber is already registered,
/// returns `Ok(LoggingGuard { installed_global: false, .. })` instead of panicking.
pub fn init_rolling_logging(
    log_dir: &Path,
    max_level: LevelFilter,
) -> Result<LoggingGuard, LoggingError> {
    let appender = build_rolling_appender(log_dir)?;
    let (non_blocking, worker_guard) = tracing_appender::non_blocking(appender);

    let subscriber = tracing_subscriber::fmt()
        .with_max_level(max_level)
        .with_ansi(false)
        .with_target(true)
        .with_thread_names(true)
        .with_writer(non_blocking)
        .finish();

    let installed_global = tracing::subscriber::set_global_default(subscriber).is_ok();

    Ok(LoggingGuard {
        _worker_guard: worker_guard,
        log_dir: log_dir.to_path_buf(),
        installed_global,
    })
}
