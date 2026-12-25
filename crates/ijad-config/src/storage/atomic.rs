//! Crash-safe atomic file writer (`<file>.tmp` + `sync_all()` + atomic replace,
//! `TECHNICAL_DESIGN.md` Section 7.3 & `AGENTS.md` Section 5).
//!
//! Rust's `std::fs::rename` calls `MoveFileExW(..., MOVEFILE_REPLACE_EXISTING)`
//! on Windows and atomic `rename(2)` on POSIX when source and destination reside
//! in the same directory, keeping this module `#![forbid(unsafe_code)]`.

use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use crate::error::{ConfigError, ConfigResult};

static TMP_SEQUENCE: AtomicU64 = AtomicU64::new(1);

/// Writes `bytes` atomically to `path`:
/// 1. Ensures parent directories exist.
/// 2. Creates a unique sibling temp file in the same directory.
/// 3. Writes all bytes and flushes to disk via `File::sync_all()`.
/// 4. Closes the file handle and atomically replaces `path` via `fs::rename`.
///
/// If any step fails before rename, the temporary file is removed and any
/// pre-existing target file remains completely untouched.
pub fn atomic_write_bytes(path: &Path, bytes: &[u8]) -> ConfigResult<()> {
    let parent = path.parent().unwrap_or_else(|| Path::new("."));
    if !parent.as_os_str().is_empty() {
        fs::create_dir_all(parent).map_err(|source| ConfigError::Io {
            path: parent.to_path_buf(),
            operation: "create_dir_all",
            source,
        })?;
    }

    let tmp_path = allocate_temp_path(path);
    let write_res = (|| -> std::io::Result<()> {
        let mut file = OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&tmp_path)?;
        file.write_all(bytes)?;
        file.sync_all()?;
        Ok(())
    })();

    if let Err(source) = write_res {
        let _ = fs::remove_file(&tmp_path);
        return Err(ConfigError::Io {
            path: tmp_path,
            operation: "atomic_write_tmp",
            source,
        });
    }

    if let Err(source) = fs::rename(&tmp_path, path) {
        let _ = fs::remove_file(&tmp_path);
        return Err(ConfigError::Io {
            path: path.to_path_buf(),
            operation: "atomic_rename",
            source,
        });
    }

    Ok(())
}

/// Reads a bounded UTF-8 configuration file from disk, rejecting oversized files
/// (`> max_bytes`) before parsing.
pub fn read_bounded_utf8(path: &Path, max_bytes: usize) -> ConfigResult<String> {
    let metadata = fs::metadata(path).map_err(|source| ConfigError::Io {
        path: path.to_path_buf(),
        operation: "metadata",
        source,
    })?;
    let file_len = usize::try_from(metadata.len()).unwrap_or(usize::MAX);
    if file_len > max_bytes {
        return Err(ConfigError::FileTooLarge {
            path: path.to_path_buf(),
            size: file_len,
            max_bytes,
        });
    }

    let raw = fs::read(path).map_err(|source| ConfigError::Io {
        path: path.to_path_buf(),
        operation: "read",
        source,
    })?;
    if raw.len() > max_bytes {
        return Err(ConfigError::FileTooLarge {
            path: path.to_path_buf(),
            size: raw.len(),
            max_bytes,
        });
    }

    String::from_utf8(raw).map_err(|err| ConfigError::TomlSyntax {
        path: path.to_path_buf(),
        span: None,
        message: format!("invalid UTF-8 encoding: {err}"),
    })
}

/// Returns `true` when `path` is an internal atomic temp file (`.ijad.*.tmp`)
/// or pre-migration backup (`.bak`) that hot-reload watchers should ignore.
#[must_use]
pub fn is_scratch_or_backup_file(path: &Path) -> bool {
    let Some(name) = path.file_name().and_then(|n| n.to_str()) else {
        return false;
    };
    name.ends_with(".tmp") || name.ends_with(".bak") || name.contains(".ijad.")
}

fn allocate_temp_path(target: &Path) -> PathBuf {
    let parent = target.parent().unwrap_or_else(|| Path::new("."));
    let stem = target
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("config.toml");
    let pid = std::process::id();
    let seq = TMP_SEQUENCE.fetch_add(1, Ordering::Relaxed);
    parent.join(format!(".{stem}.ijad.{pid}.{seq}.tmp"))
}
