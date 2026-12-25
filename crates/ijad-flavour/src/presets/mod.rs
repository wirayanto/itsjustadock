//! Built-in Multi-HIG flavour presets (`Fluent`, `Glass`, `Adwaita`, `Breeze`),
//! Layer 0 compiled engine fallback, and in-memory [`FlavourRegistry`].

pub mod adwaita;
pub mod breeze;
pub mod fluent;
pub mod glass;

use std::collections::BTreeMap;

use ijad_core::FlavourId;

use crate::error::{FlavourError, FlavourResult};
use crate::model::FlavourManifest;

pub use adwaita::adwaita_manifest;
pub use breeze::breeze_manifest;
pub use fluent::fluent_manifest;
pub use glass::glass_manifest;

/// Layer 0 — Compiled Engine Defaults (`TECHNICAL_DESIGN.md` Section 4.1).
///
/// Guaranteed non-failing fallback identical to the default `Fluent` baseline
/// so corrupt or missing external theme packs can never crash rendering.
#[must_use]
pub fn engine_default_manifest() -> FlavourManifest {
    fluent_manifest()
}

/// Returns the built-in manifest for one of the 4 official flavours
/// (`fluent`, `glass`, `adwaita`, `breeze`), or `None` for custom IDs.
#[must_use]
pub fn builtin_manifest(id: &FlavourId) -> Option<FlavourManifest> {
    match id.as_str() {
        FlavourId::FLUENT => Some(fluent_manifest()),
        FlavourId::GLASS => Some(glass_manifest()),
        FlavourId::ADWAITA => Some(adwaita_manifest()),
        FlavourId::BREEZE => Some(breeze_manifest()),
        _ => None,
    }
}

/// Returns all 4 official built-in flavour manifests in canonical gallery order:
/// `Fluent`, `Glass`, `Adwaita`, `Breeze`.
#[must_use]
pub fn all_builtin_manifests() -> Vec<FlavourManifest> {
    vec![
        fluent_manifest(),
        glass_manifest(),
        adwaita_manifest(),
        breeze_manifest(),
    ]
}

/// Registry storing the 4 official built-in flavours plus optional validated
/// community `.ijadflavour` manifests.
#[derive(Debug, Clone)]
pub struct FlavourRegistry {
    manifests: BTreeMap<FlavourId, FlavourManifest>,
}

impl Default for FlavourRegistry {
    fn default() -> Self {
        Self::with_builtins()
    }
}

impl FlavourRegistry {
    /// Creates a registry pre-populated with all 4 official flavours.
    #[must_use]
    pub fn with_builtins() -> Self {
        let mut manifests = BTreeMap::new();
        for manifest in all_builtin_manifests() {
            manifests.insert(manifest.id.clone(), manifest);
        }
        Self { manifests }
    }

    /// Registers or updates a validated custom flavour manifest.
    ///
    /// Built-in IDs (`fluent`, `glass`, `adwaita`, `breeze`) cannot be overwritten
    /// by external manifests to preserve guaranteed engine fallbacks.
    pub fn register_custom(&mut self, manifest: FlavourManifest) -> FlavourResult<()> {
        if manifest.id.is_builtin() {
            return Err(FlavourError::InvalidManifestField {
                field: "id",
                reason: format!(
                    "built-in flavour `{}` cannot be overwritten by a custom pack",
                    manifest.id
                ),
            });
        }
        let sanitized = manifest.sanitized();
        self.manifests.insert(sanitized.id.clone(), sanitized);
        Ok(())
    }

    /// Looks up a manifest by [`FlavourId`].
    #[must_use]
    pub fn get(&self, id: &FlavourId) -> Option<&FlavourManifest> {
        self.manifests.get(id)
    }

    /// Looks up a manifest by [`FlavourId`], returning [`FlavourError::UnknownFlavour`] if absent.
    pub fn require(&self, id: &FlavourId) -> FlavourResult<&FlavourManifest> {
        self.get(id)
            .ok_or_else(|| FlavourError::UnknownFlavour(id.to_string()))
    }

    /// Looks up `id` or gracefully falls back to Layer 0 (`Fluent`) if missing.
    #[must_use]
    pub fn get_or_fallback(&self, id: &FlavourId) -> FlavourManifest {
        self.get(id)
            .cloned()
            .unwrap_or_else(engine_default_manifest)
    }

    /// Lists all registered flavour manifests in deterministic ID order.
    pub fn iter(&self) -> impl Iterator<Item = &FlavourManifest> {
        self.manifests.values()
    }

    /// Number of registered flavours.
    #[must_use]
    pub fn len(&self) -> usize {
        self.manifests.len()
    }

    /// Returns `true` if the registry contains no flavours.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.manifests.is_empty()
    }
}
