//! Declarative `flavour.toml` manifest parser, schema validator, and serializer
//! (`TECHNICAL_DESIGN.md` Section 7.2).

use ijad_core::FlavourId;

use crate::error::{FlavourError, FlavourResult};
use crate::model::{FLAVOUR_SCHEMA_VERSION, FlavourManifest};

/// Maximum permitted byte length of a `flavour.toml` manifest (`256 KB`,
/// per `RESEARCH.md` Topic 118).
pub const MAX_FLAVOUR_TOML_BYTES: usize = 256 * 1024;

/// Maximum permitted length of a flavour's human-readable `name` field.
pub const MAX_FLAVOUR_NAME_CHARS: usize = 64;

/// Parses and validates a `flavour.toml` document, clamping all numeric tokens
/// into safe compositor ranges.
pub fn parse_flavour_toml(input: &str) -> FlavourResult<FlavourManifest> {
    if input.len() > MAX_FLAVOUR_TOML_BYTES {
        return Err(FlavourError::InvalidManifestField {
            field: "flavour.toml",
            reason: format!(
                "manifest size {} bytes exceeds maximum {} bytes",
                input.len(),
                MAX_FLAVOUR_TOML_BYTES
            ),
        });
    }

    let manifest: FlavourManifest =
        toml::from_str(input).map_err(|err| FlavourError::TomlParse(err.to_string()))?;

    validate_manifest(&manifest)
}

/// Validates schema version, slug syntax, and metadata on a [`FlavourManifest`],
/// returning a numerically sanitized copy.
pub fn validate_manifest(manifest: &FlavourManifest) -> FlavourResult<FlavourManifest> {
    if manifest.schema_version != FLAVOUR_SCHEMA_VERSION {
        return Err(FlavourError::UnsupportedSchemaVersion {
            found: manifest.schema_version,
            supported: FLAVOUR_SCHEMA_VERSION,
        });
    }

    // Re-validate `FlavourId` slug grammar after serde deserialization.
    let validated_id =
        FlavourId::new(manifest.id.as_str()).map_err(|err| FlavourError::InvalidManifestField {
            field: "id",
            reason: err.to_string(),
        })?;

    let trimmed_name = manifest.name.trim();
    if trimmed_name.is_empty() || trimmed_name.chars().count() > MAX_FLAVOUR_NAME_CHARS {
        return Err(FlavourError::InvalidManifestField {
            field: "name",
            reason: format!("flavour name must be 1..={MAX_FLAVOUR_NAME_CHARS} non-blank chars"),
        });
    }

    let mut sanitized = manifest.sanitized();
    sanitized.id = validated_id;
    Ok(sanitized)
}

/// Serializes a [`FlavourManifest`] to canonical `flavour.toml` text.
pub fn serialize_flavour_toml(manifest: &FlavourManifest) -> FlavourResult<String> {
    toml::to_string_pretty(manifest).map_err(|err| FlavourError::TomlParse(err.to_string()))
}
