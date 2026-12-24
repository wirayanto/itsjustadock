//! Serde helpers for `#RRGGBB` / `#RRGGBBAA` hex-encoded [`ijad_core::Rgba8`] tokens
//! used in `flavour.toml` and `theme.toml`.

use ijad_core::Rgba8;
use serde::{Deserialize, Deserializer, Serializer};

/// Serializes an [`Rgba8`] color as `#RRGGBB` (when opaque) or `#RRGGBBAA`.
pub fn serialize<S>(color: &Rgba8, serializer: S) -> Result<S::Ok, S::Error>
where
    S: Serializer,
{
    serializer.serialize_str(&color.to_string())
}

/// Deserializes a `#RGB`, `#RGBA`, `#RRGGBB`, or `#RRGGBBAA` string into [`Rgba8`].
pub fn deserialize<'de, D>(deserializer: D) -> Result<Rgba8, D::Error>
where
    D: Deserializer<'de>,
{
    let raw = String::deserialize(deserializer)?;
    Rgba8::from_hex(&raw).map_err(serde::de::Error::custom)
}

/// Serde helpers for `Option<Rgba8>` fields in partial TOML overrides.
pub mod option {
    use ijad_core::Rgba8;
    use serde::{Deserialize, Deserializer, Serializer};

    /// Serializes an optional [`Rgba8`] as a hex string or `None`.
    pub fn serialize<S>(color: &Option<Rgba8>, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        match color {
            Some(c) => serializer.serialize_some(&c.to_string()),
            None => serializer.serialize_none(),
        }
    }

    /// Deserializes an optional hex color string into `Option<Rgba8>`.
    pub fn deserialize<'de, D>(deserializer: D) -> Result<Option<Rgba8>, D::Error>
    where
        D: Deserializer<'de>,
    {
        let raw = Option::<String>::deserialize(deserializer)?;
        match raw {
            Some(text) => Rgba8::from_hex(&text)
                .map(Some)
                .map_err(serde::de::Error::custom),
            None => Ok(None),
        }
    }
}
