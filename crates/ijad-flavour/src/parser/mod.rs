//! Parsers and validators for declarative flavour manifests (`flavour.toml`).

pub mod manifest_toml;

pub use manifest_toml::{
    MAX_FLAVOUR_NAME_CHARS, MAX_FLAVOUR_TOML_BYTES, parse_flavour_toml, serialize_flavour_toml,
    validate_manifest,
};
