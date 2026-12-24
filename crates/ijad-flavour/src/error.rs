//! Domain errors for Multi-HIG Flavour parsing, validation, and theme resolution.

use thiserror::Error;

/// Result alias for `ijad-flavour` operations.
pub type FlavourResult<T> = Result<T, FlavourError>;

/// Errors produced when parsing, validating, or resolving desktop flavours.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum FlavourError {
    /// Failed to parse a `flavour.toml` manifest document.
    #[error("failed to parse flavour manifest TOML: {0}")]
    TomlParse(String),

    /// Unsupported `schema_version` in `flavour.toml`.
    #[error("unsupported flavour schema_version `{found}` (supported: `{supported}`)")]
    UnsupportedSchemaVersion {
        /// Version found in the manifest.
        found: u32,
        /// Maximum supported schema version.
        supported: u32,
    },

    /// Manifest metadata or identifier validation failed.
    #[error("invalid flavour manifest field `{field}`: {reason}")]
    InvalidManifestField {
        /// Name of the offending field.
        field: &'static str,
        /// Human-readable validation reason.
        reason: String,
    },

    /// Requested flavour identifier was not found in the active registry.
    #[error("unknown flavour `{0}`")]
    UnknownFlavour(String),

    /// Invalid sRGB hex color string.
    #[error("invalid color value: {0}")]
    InvalidColor(String),

    /// Automated WCAG AA contrast validation failed.
    #[error("WCAG AA contrast check failed ({violations} violation(s))")]
    WcagContrastFailed {
        /// Number of failing color pairs.
        violations: usize,
    },
}

impl From<ijad_core::CoreError> for FlavourError {
    fn from(err: ijad_core::CoreError) -> Self {
        match err {
            ijad_core::CoreError::InvalidColor(msg) => Self::InvalidColor(msg),
            other => Self::InvalidManifestField {
                field: "core",
                reason: other.to_string(),
            },
        }
    }
}
