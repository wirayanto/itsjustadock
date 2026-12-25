//! Configuration storage engine: crash-safe atomic writes, comment-preserving
//! `toml_edit` patching, BLAKE3 anti-reload-loop tracking, and [`ConfigStore`].

pub mod atomic;
pub mod document;
pub mod hash_tracker;
pub mod store;

pub use atomic::{atomic_write_bytes, is_scratch_or_backup_file, read_bounded_utf8};
pub use document::{TomlDocumentEditor, render_struct_preserving_comments};
pub use hash_tracker::WriteHashTracker;
pub use store::{ConfigStore, ReloadOutcome};
