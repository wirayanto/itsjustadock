#![forbid(unsafe_code)]
//! Configuration persistence, modular TOML schemas, migrations, and hot-reload
//! engine for `ItsJustADock` (Layer 2 Application Service).
//!
//! ## Clean Architecture Modules
//!
//! - [`error`] — Typed configuration errors, 1-indexed [`TomlSpan`] locations,
//!   and tray/Settings [`ReloadDiagnostic`] formatting.
//! - [`schema`] — Split local (`bootstrap.toml`, `runtime_state.toml`),
//!   portable sync (`app.toml`, `theme.toml`, `docks.toml`, `zones-rules.toml`,
//!   `widgets.toml`), and machine-local EDID layout (`machines/<id>.toml`)
//!   schemas plus Portable Mode (`portable.flag`) path resolution.
//! - [`migration`] — Extensible forward schema migration framework (`v1 -> vN`)
//!   operating in-place via `toml_edit` with automatic pre-migration `.bak`
//!   backups.
//! - [`storage`] — Crash-safe atomic writer (`.tmp` + `sync_all()` + atomic
//!   replace), comment-preserving [`TomlDocumentEditor`], BLAKE3
//!   [`WriteHashTracker`], and last-known-good [`ConfigStore`].
//! - [`watcher`] — `notify 9.0` filesystem watcher paired with a deterministic
//!   pure-Rust [`DebounceEngine`] (`120 ms` default) and BLAKE3 self-write
//!   suppression (zero reload loops).
//!
//! This crate is strictly `#![forbid(unsafe_code)]` and compiles/tests
//! deterministically on both Linux and Windows (`x64` & `ARM64`).

pub mod error;
pub mod migration;
pub mod schema;
pub mod storage;
pub mod watcher;

pub use error::{ConfigError, ConfigResult, ReloadDiagnostic, TomlSpan, byte_offset_to_line_col};
pub use migration::{MigrationOutcome, MigrationRegistry, MigrationStep, backup_path_for};
pub use schema::{
    APP_CONFIG_FILE_NAME, APP_DIR_NAME, AppConfig, BOOTSTRAP_FILE_NAME, BootstrapConfig,
    CONFIG_SCHEMA_VERSION, ClockStyle, ConfigFileKind, ConfigPaths, ConfigSnapshot,
    DOCKS_CONFIG_FILE_NAME, DockDefinition, DockItemConfig, DockPlacement, DocksConfig,
    ExplorerIconsMode, FLAVOURS_DIR_NAME, FolderStackSort, FolderStackView, FullscreenPauseConfig,
    FullscreenPauseScope, HotkeysConfig, MACHINES_DIR_NAME, MAX_CONFIG_FILE_BYTES, MachineId,
    MachineLayoutConfig, ModulesConfig, PORTABLE_DATA_DIR, PORTABLE_FLAG_FILE,
    RUNTIME_STATE_FILE_NAME, RuntimeStateConfig, StorageMode, THEME_CONFIG_FILE_NAME, ThemeConfig,
    TopologyLayout, VisualizerStyle, WIDGETS_CONFIG_FILE_NAME, WIDGETS_DIR_NAME, WidgetDefinition,
    WidgetPlacement, WidgetSpec, WidgetsConfig, ZONES_RULES_FILE_NAME, ZoneAutoRule,
    ZoneDefinition, ZoneItemKind, ZoneKind, ZonePlacement, ZoneSortBy, ZonesRulesConfig,
};
pub use storage::{
    ConfigStore, ReloadOutcome, TomlDocumentEditor, WriteHashTracker, atomic_write_bytes,
    is_scratch_or_backup_file, read_bounded_utf8, render_struct_preserving_comments,
};
pub use watcher::{ConfigWatcher, DEFAULT_DEBOUNCE_MS, DebounceEngine, WatchEvent};

/// Semantic crate version reported by the workspace.
pub const CRATE_VERSION: &str = env!("CARGO_PKG_VERSION");
