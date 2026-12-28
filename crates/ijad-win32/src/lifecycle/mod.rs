//! Process lifecycle utilities: single-instance Named Mutex and packaging-aware
//! Auto-Start.

pub mod autostart;
pub mod mutex;
pub mod sta;

#[cfg(windows)]
pub use autostart::{
    AutoStartManager, MsixStartupTask, RegistryAutoStart, current_package_full_name,
    detect_packaging,
};
pub use autostart::{
    AutoStartState, DEFAULT_MSIX_STARTUP_TASK_ID, DEFAULT_RUN_REGISTRY_SUBKEY,
    DEFAULT_RUN_VALUE_NAME, PORTABLE_FLAG_FILE, PackagingKind, build_run_command_line,
    classify_packaging,
};
pub use mutex::{
    MAX_MUTEX_NAME_LEN, SINGLE_INSTANCE_MUTEX_PREFIX, mutex_name_for_sid, validate_mutex_name,
};
#[cfg(windows)]
pub use mutex::{SingleInstanceGuard, SingleInstanceLock};
pub use sta::{ProcessMemoryStats, normalize_locale_tag};
#[cfg(windows)]
pub use sta::{StaApartmentGuard, current_process_memory_stats, current_user_locale_name};
