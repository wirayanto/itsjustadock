//! Core Runner startup infrastructure: CLI parsing, Portable/Standard path
//! resolution, local rolling `tracing` logs, and panic recovery registry.

pub mod cli;
pub mod logging;
pub mod panic_hook;
pub mod paths;

pub use cli::{CliAction, CliError, CliOptions, usage_text, version_text};
pub use logging::{
    LOG_FILE_PREFIX, LOG_FILE_SUFFIX, LoggingError, LoggingGuard, MAX_ROTATED_LOG_FILES,
    build_rolling_appender, init_rolling_logging,
};
pub use panic_hook::{
    EmergencyCleanupGuard, EmergencyCleanupRegistry, global_cleanup_registry, install_panic_hook,
    runtime_state_needs_explorer_recovery, write_local_panic_report,
};
pub use paths::{
    LOGS_DIR_NAME, RunnerDirectories, SETTINGS_EXE_NAME, UPDATE_CHECK_COMPILED_IN,
    default_machine_id, is_portable, logs_dir_for,
};
