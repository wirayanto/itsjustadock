//! Extensible schema migration framework (`v1 -> vN`) preserving user comments
//! via `toml_edit::DocumentMut` and creating automatic pre-migration backups
//! (`PRD.md` Section 6.4 & `BUILD_PLAN.md` `P0-04`).

use std::collections::BTreeMap;
use std::path::Path;

use toml_edit::{DocumentMut, Item, Value};

use crate::error::{ConfigError, ConfigResult};
use crate::schema::CONFIG_SCHEMA_VERSION;

/// A single forward schema migration step (`source_version` → `target_version`)
/// operating in-place on a comment-preserving [`toml_edit::DocumentMut`].
pub trait MigrationStep: Send + Sync {
    /// Schema version this step upgrades from.
    fn source_version(&self) -> u32;

    /// Schema version this step upgrades to (must be strictly greater than
    /// `source_version`).
    fn target_version(&self) -> u32;

    /// Concise human-readable description recorded in migration reports/logs.
    fn description(&self) -> &'static str;

    /// Mutates `doc` in-place to conform to `target_version()`.
    fn apply(&self, doc: &mut DocumentMut) -> Result<(), String>;
}

/// Result of inspecting and optionally migrating a TOML configuration document.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MigrationOutcome {
    /// Original `schema_version` found in the file (`0` when omitted).
    pub original_version: u32,
    /// Resulting `schema_version` after migration.
    pub final_version: u32,
    /// `true` when the document was modified by at least one migration step or
    /// missing-header normalization.
    pub migrated: bool,
    /// Comment-preserving rendered TOML text after migration.
    pub rendered_toml: String,
    /// Ordered descriptions of every step applied.
    pub applied_steps: Vec<String>,
}

/// Registry of ordered forward migrations up to `target_version` (`v1` by default).
pub struct MigrationRegistry {
    target_version: u32,
    steps: BTreeMap<u32, Box<dyn MigrationStep>>,
}

impl Default for MigrationRegistry {
    fn default() -> Self {
        Self::new(CONFIG_SCHEMA_VERSION)
    }
}

impl MigrationRegistry {
    /// Creates an empty migration registry targeting `target_version`.
    #[must_use]
    pub fn new(target_version: u32) -> Self {
        Self {
            target_version,
            steps: BTreeMap::new(),
        }
    }

    /// Returns the maximum schema version supported by this registry.
    #[must_use]
    pub const fn target_version(&self) -> u32 {
        self.target_version
    }

    /// Registers a forward migration step (`source_version < target_version <= registry target`).
    pub fn register<S>(&mut self, step: S) -> ConfigResult<()>
    where
        S: MigrationStep + 'static,
    {
        let from = step.source_version();
        let to = step.target_version();
        if to <= from || to > self.target_version {
            return Err(ConfigError::Validation {
                field: "migration_step",
                reason: format!(
                    "invalid migration step v{from} -> v{to} for target v{}",
                    self.target_version
                ),
            });
        }
        self.steps.insert(from, Box::new(step));
        Ok(())
    }

    /// Parses `source` via `toml_edit`, checks `schema_version`, rejects future
    /// versions, and applies any registered forward migrations while preserving
    /// user `# comments` and formatting.
    pub fn migrate_str(&self, path: &Path, source: &str) -> ConfigResult<MigrationOutcome> {
        let mut doc = source
            .parse::<DocumentMut>()
            .map_err(|err| ConfigError::from_toml_edit(path, source, &err))?;

        let original_version = read_schema_version(path, &doc)?;

        if original_version > self.target_version {
            return Err(ConfigError::UnsupportedSchemaVersion {
                path: path.to_path_buf(),
                found: original_version,
                max_supported: self.target_version,
            });
        }

        let mut current = original_version;
        let mut applied_steps = Vec::new();
        let mut migrated = false;

        // Normalize legacy/minimal hand-authored files that omit `schema_version`.
        if current == 0 {
            doc["schema_version"] = Item::Value(Value::from(1_i64));
            current = 1;
            migrated = true;
            applied_steps.push("normalize missing schema_version to v1".to_owned());
        }

        // Apply registered forward migration steps `v1 -> v2 -> ... -> target_version`.
        while current < self.target_version {
            let Some(step) = self.steps.get(&current) else {
                return Err(ConfigError::MigrationFailed {
                    path: path.to_path_buf(),
                    from: current,
                    to: self.target_version,
                    reason: format!("no migration step registered from v{current}"),
                });
            };
            let next = step.target_version();
            step.apply(&mut doc)
                .map_err(|reason| ConfigError::MigrationFailed {
                    path: path.to_path_buf(),
                    from: current,
                    to: next,
                    reason,
                })?;

            // Preserve existing decor on `schema_version` while updating its integer value.
            set_schema_version_preserving_decor(&mut doc, next);
            applied_steps.push(step.description().to_owned());
            current = next;
            migrated = true;
        }

        let rendered_toml = if migrated {
            doc.to_string()
        } else {
            source.to_owned()
        };

        Ok(MigrationOutcome {
            original_version,
            final_version: current,
            migrated,
            rendered_toml,
            applied_steps,
        })
    }
}

/// Computes the sibling pre-migration backup path (`<file>.v<old>.bak`).
#[must_use]
pub fn backup_path_for(path: &Path, from_version: u32) -> std::path::PathBuf {
    let mut os = path.as_os_str().to_os_string();
    os.push(format!(".v{from_version}.bak"));
    std::path::PathBuf::from(os)
}

fn read_schema_version(path: &Path, doc: &DocumentMut) -> ConfigResult<u32> {
    match doc.get("schema_version") {
        None => Ok(0),
        Some(item) => {
            let Some(raw) = item.as_integer() else {
                return Err(ConfigError::Validation {
                    field: "schema_version",
                    reason: format!(
                        "`schema_version` in `{}` must be a positive integer",
                        path.display()
                    ),
                });
            };
            u32::try_from(raw).map_err(|_| ConfigError::Validation {
                field: "schema_version",
                reason: format!(
                    "`schema_version` `{raw}` in `{}` is out of valid u32 range",
                    path.display()
                ),
            })
        }
    }
}

fn set_schema_version_preserving_decor(doc: &mut DocumentMut, version: u32) {
    let mut new_val = Value::from(i64::from(version));
    if let Some(existing) = doc.get("schema_version").and_then(Item::as_value) {
        *new_val.decor_mut() = existing.decor().clone();
    }
    doc["schema_version"] = Item::Value(new_val);
}
