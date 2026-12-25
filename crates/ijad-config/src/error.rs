//! Typed configuration errors, source span diagnostics, and result aliases.

use std::fmt;
use std::path::{Path, PathBuf};

use thiserror::Error;

/// Result alias for `ijad-config` operations.
pub type ConfigResult<T> = Result<T, ConfigError>;

/// Source location span for TOML syntax errors (1-indexed line & column plus
/// UTF-8 byte offsets).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct TomlSpan {
    /// Inclusive starting byte offset in the TOML source text.
    pub start: usize,
    /// Exclusive ending byte offset in the TOML source text.
    pub end: usize,
    /// 1-indexed line number corresponding to `start`.
    pub line: usize,
    /// 1-indexed Unicode scalar column corresponding to `start`.
    pub column: usize,
}

impl TomlSpan {
    /// Constructs a [`TomlSpan`] from a byte range and source text.
    #[must_use]
    pub fn from_byte_range(source: &str, start: usize, end: usize) -> Self {
        let clamped_start = start.min(source.len());
        let clamped_end = end.clamp(clamped_start, source.len());
        let (line, column) = byte_offset_to_line_col(source, clamped_start);
        Self {
            start: clamped_start,
            end: clamped_end,
            line,
            column,
        }
    }
}

impl fmt::Display for TomlSpan {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "line {}, column {}", self.line, self.column)
    }
}

/// Structured syntax or validation diagnostic emitted when a hot-reload fails
/// while retaining the last-known-good configuration.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReloadDiagnostic {
    /// Path to the configuration file that failed to reload.
    pub path: PathBuf,
    /// Optional 1-indexed line/column span reported by `toml_edit` / `toml`.
    pub span: Option<TomlSpan>,
    /// Human-readable error description suitable for tray / Settings diagnostics.
    pub message: String,
}

impl ReloadDiagnostic {
    /// Formats a concise user-facing diagnostic citing filename and line number.
    #[must_use]
    pub fn summary(&self) -> String {
        let filename = self
            .path
            .file_name()
            .and_then(|n| n.to_str())
            .map_or_else(|| self.path.display().to_string(), str::to_owned);
        match self.span {
            Some(span) => format!("{filename}:{}:{}: {}", span.line, span.column, self.message),
            None => format!("{filename}: {}", self.message),
        }
    }
}

impl fmt::Display for ReloadDiagnostic {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.summary())
    }
}

/// Errors produced when discovering, parsing, validating, migrating, saving, or
/// watching configuration files.
#[derive(Debug, Error)]
pub enum ConfigError {
    /// Filesystem I/O failure during read, temp write, sync, or atomic rename.
    #[error("I/O error during {operation} on `{}`: {source}", path.display())]
    Io {
        /// File or directory path involved in the operation.
        path: PathBuf,
        /// Short operation label (e.g., `"read"`, `"atomic_write"`).
        operation: &'static str,
        /// Underlying OS I/O error.
        #[source]
        source: std::io::Error,
    },

    /// TOML syntax or schema deserialization failure with optional source span.
    #[error("TOML syntax error in `{}`{}: {message}", path.display(), format_span_suffix(*span))]
    TomlSyntax {
        /// Path to the malformed TOML file.
        path: PathBuf,
        /// Optional source location (`line`, `column`, byte offsets).
        span: Option<TomlSpan>,
        /// Parser or deserializer error message.
        message: String,
    },

    /// Failed to serialize a configuration structure to TOML.
    #[error("failed to serialize TOML for `{}`: {message}", path.display())]
    TomlSerialize {
        /// Target file path.
        path: PathBuf,
        /// Serializer failure description.
        message: String,
    },

    /// Configuration file declares a newer `schema_version` than this build supports.
    #[error(
        "unsupported schema_version `{found}` in `{}` (max supported: `{max_supported}`)",
        path.display()
    )]
    UnsupportedSchemaVersion {
        /// Path to the incompatible file.
        path: PathBuf,
        /// Schema version found in the file.
        found: u32,
        /// Highest schema version supported by this crate.
        max_supported: u32,
    },

    /// A schema migration step failed.
    #[error(
        "failed to migrate `{}` from v{from} to v{to}: {reason}",
        path.display()
    )]
    MigrationFailed {
        /// Path to the configuration file being migrated.
        path: PathBuf,
        /// Source schema version.
        from: u32,
        /// Target schema version.
        to: u32,
        /// Human-readable reason for failure.
        reason: String,
    },

    /// Semantic validation failed for a configuration field.
    #[error("invalid configuration field `{field}`: {reason}")]
    Validation {
        /// Field or section name.
        field: &'static str,
        /// Human-readable validation failure reason.
        reason: String,
    },

    /// Configuration file exceeds the safety byte budget.
    #[error(
        "configuration file `{}` is {size} bytes (max allowed: {max_bytes} bytes)",
        path.display()
    )]
    FileTooLarge {
        /// Path to the oversized file.
        path: PathBuf,
        /// Actual byte length.
        size: usize,
        /// Configured upper bound.
        max_bytes: usize,
    },

    /// Filesystem watcher initialization or runtime error.
    #[error("configuration watcher error: {0}")]
    Watcher(String),
}

impl ConfigError {
    /// Converts a [`ConfigError`] into a [`ReloadDiagnostic`] suitable for tray
    /// notifications and Settings diagnostics.
    #[must_use]
    pub fn to_diagnostic(&self, fallback_path: &Path) -> ReloadDiagnostic {
        match self {
            Self::TomlSyntax {
                path,
                span,
                message,
            } => ReloadDiagnostic {
                path: path.clone(),
                span: *span,
                message: message.clone(),
            },
            Self::Io { path, .. }
            | Self::TomlSerialize { path, .. }
            | Self::UnsupportedSchemaVersion { path, .. }
            | Self::MigrationFailed { path, .. }
            | Self::FileTooLarge { path, .. } => ReloadDiagnostic {
                path: path.clone(),
                span: None,
                message: self.to_string(),
            },
            Self::Validation { .. } | Self::Watcher(_) => ReloadDiagnostic {
                path: fallback_path.to_path_buf(),
                span: None,
                message: self.to_string(),
            },
        }
    }

    /// Constructs a [`ConfigError::TomlSyntax`] from a `toml_edit::TomlError`.
    #[must_use]
    pub fn from_toml_edit(
        path: impl Into<PathBuf>,
        source: &str,
        err: &toml_edit::TomlError,
    ) -> Self {
        let span = err
            .span()
            .map(|range| TomlSpan::from_byte_range(source, range.start, range.end));
        Self::TomlSyntax {
            path: path.into(),
            span,
            message: err.message().to_owned(),
        }
    }

    /// Constructs a [`ConfigError::TomlSyntax`] from a `toml::de::Error`.
    #[must_use]
    pub fn from_toml_de(path: impl Into<PathBuf>, source: &str, err: &toml::de::Error) -> Self {
        let span = err
            .span()
            .map(|range| TomlSpan::from_byte_range(source, range.start, range.end));
        Self::TomlSyntax {
            path: path.into(),
            span,
            message: err.message().to_owned(),
        }
    }
}

/// Computes the 1-indexed `(line, column)` location for a UTF-8 byte offset
/// inside `source`.
#[must_use]
pub fn byte_offset_to_line_col(source: &str, offset: usize) -> (usize, usize) {
    let clamped = floor_char_boundary(source, offset.min(source.len()));
    let prefix = &source[..clamped];
    let mut line = 1usize;
    let mut col = 1usize;
    for ch in prefix.chars() {
        if ch == '\n' {
            line += 1;
            col = 1;
        } else {
            col += 1;
        }
    }
    (line, col)
}

fn floor_char_boundary(s: &str, mut idx: usize) -> usize {
    if idx >= s.len() {
        return s.len();
    }
    while idx > 0 && !s.is_char_boundary(idx) {
        idx -= 1;
    }
    idx
}

fn format_span_suffix(span: Option<TomlSpan>) -> String {
    match span {
        Some(s) => format!(" ({s})"),
        None => String::new(),
    }
}
