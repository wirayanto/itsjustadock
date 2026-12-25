//! High-level configuration persistence and hot-reload store (`ConfigStore`)
//! coordinating [`ConfigPaths`], [`WriteHashTracker`], [`MigrationRegistry`],
//! comment-preserving [`TomlDocumentEditor`], and crash-safe atomic writes.

use std::path::Path;

use serde::Serialize;
use serde::de::DeserializeOwned;

use crate::error::{ConfigError, ConfigResult, ReloadDiagnostic};
use crate::migration::{MigrationRegistry, backup_path_for};
use crate::schema::{
    AppConfig, BootstrapConfig, ConfigFileKind, ConfigPaths, ConfigSnapshot, DocksConfig,
    MAX_CONFIG_FILE_BYTES, MachineLayoutConfig, RuntimeStateConfig, ThemeConfig, WidgetsConfig,
    ZonesRulesConfig,
};
use crate::storage::atomic::{atomic_write_bytes, read_bounded_utf8};
use crate::storage::document::{TomlDocumentEditor, render_struct_preserving_comments};
use crate::storage::hash_tracker::WriteHashTracker;

/// Outcome of attempting to hot-reload a single configuration file from disk.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ReloadOutcome {
    /// File bytes matched the last BLAKE3 self-write hash; skipped with zero loop.
    SkippedSelfWrite {
        /// File category that matched our own write.
        kind: ConfigFileKind,
    },
    /// File was externally modified, validated, and merged into the active snapshot.
    Reloaded {
        /// File category that was reloaded.
        kind: ConfigFileKind,
        /// BLAKE3 hash of the accepted file contents.
        hash: blake3::Hash,
        /// `true` if a schema migration ran and persisted an upgraded document.
        migrated: bool,
    },
    /// File failed syntax parsing or validation; previous last-known-good state
    /// was retained intact.
    ErrorPreservedPrevious {
        /// File category that failed to parse or validate.
        kind: ConfigFileKind,
        /// Diagnostic citing filename, optional `line:column`, and error reason.
        diagnostic: ReloadDiagnostic,
    },
}

/// Manages loading, migrating, validating, comment-preserving atomic saving,
/// and last-known-good hot-reloading for all `ItsJustADock` TOML files.
pub struct ConfigStore {
    paths: ConfigPaths,
    hash_tracker: WriteHashTracker,
    migrations: MigrationRegistry,
    snapshot: ConfigSnapshot,
}

impl ConfigStore {
    /// Opens a [`ConfigStore`] from explicit OS base directories (`exe_dir`,
    /// `local_app_data`, `roaming_app_data`), automatically detecting Portable
    /// Mode (`portable.flag`) and reading `bootstrap.toml` if present.
    pub fn open_from_dirs(
        exe_dir: &Path,
        local_app_data: &Path,
        roaming_app_data: &Path,
    ) -> ConfigResult<Self> {
        let migrations = MigrationRegistry::default();
        let hash_tracker = WriteHashTracker::new();

        let (_, local_dir) = ConfigPaths::resolve_bootstrap_location(exe_dir, local_app_data);
        let bootstrap_path = local_dir.join(crate::schema::BOOTSTRAP_FILE_NAME);
        let bootstrap = if bootstrap_path.is_file() {
            let (cfg, _) = load_and_migrate::<BootstrapConfig>(
                &bootstrap_path,
                &migrations,
                &hash_tracker,
                BootstrapConfig::validate,
            )?;
            cfg
        } else {
            BootstrapConfig::default()
        };

        let paths = ConfigPaths::resolve(exe_dir, local_app_data, roaming_app_data, &bootstrap);
        let mut store = Self {
            paths,
            hash_tracker,
            migrations,
            snapshot: ConfigSnapshot {
                bootstrap,
                ..ConfigSnapshot::default()
            },
        };
        store.load_all_existing()?;
        Ok(store)
    }

    /// Creates a [`ConfigStore`] bound directly to pre-resolved [`ConfigPaths`].
    #[must_use]
    pub fn with_paths(paths: ConfigPaths) -> Self {
        Self {
            paths,
            hash_tracker: WriteHashTracker::new(),
            migrations: MigrationRegistry::default(),
            snapshot: ConfigSnapshot::default(),
        }
    }

    /// Replaces the migration registry (useful for custom/future schema versions
    /// and migration tests).
    #[must_use]
    pub fn with_migrations(mut self, migrations: MigrationRegistry) -> Self {
        self.migrations = migrations;
        self
    }

    /// Returns the active resolved [`ConfigPaths`].
    #[must_use]
    pub fn paths(&self) -> &ConfigPaths {
        &self.paths
    }

    /// Returns a cloneable handle to the shared [`WriteHashTracker`] for passing
    /// to [`crate::watcher::ConfigWatcher`].
    #[must_use]
    pub fn hash_tracker(&self) -> WriteHashTracker {
        self.hash_tracker.clone()
    }

    /// Returns the current last-known-good [`ConfigSnapshot`].
    #[must_use]
    pub fn snapshot(&self) -> &ConfigSnapshot {
        &self.snapshot
    }

    /// Returns `true` when `app.toml` does not yet exist on disk (triggering
    /// First-Run Onboarding per `PRD.md` `FR-CORE-02`).
    #[must_use]
    pub fn is_first_run(&self) -> bool {
        !self.paths.path_for(ConfigFileKind::App).is_file()
    }

    /// Loads every existing configuration file on disk into the in-memory
    /// snapshot, leaving missing files at their safe defaults.
    pub fn load_all_existing(&mut self) -> ConfigResult<()> {
        for kind in ConfigFileKind::ALL {
            let path = self.paths.path_for(kind);
            if path.is_file() {
                self.load_file_strict(kind)?;
            }
        }
        Ok(())
    }

    /// Writes default configuration files for any file that does not yet exist
    /// on disk (preserving any files already present).
    pub fn ensure_default_files(&mut self) -> ConfigResult<()> {
        let snapshot = self.snapshot.clone();
        if !self.paths.path_for(ConfigFileKind::Bootstrap).is_file() {
            self.save_bootstrap(&snapshot.bootstrap)?;
        }
        if !self.paths.path_for(ConfigFileKind::RuntimeState).is_file() {
            self.save_runtime_state(&snapshot.runtime_state)?;
        }
        if !self.paths.path_for(ConfigFileKind::App).is_file() {
            self.save_app(&snapshot.app)?;
        }
        if !self.paths.path_for(ConfigFileKind::Theme).is_file() {
            self.save_theme(&snapshot.theme)?;
        }
        if !self.paths.path_for(ConfigFileKind::Docks).is_file() {
            self.save_docks(&snapshot.docks)?;
        }
        if !self.paths.path_for(ConfigFileKind::ZonesRules).is_file() {
            self.save_zones_rules(&snapshot.zones_rules)?;
        }
        if !self.paths.path_for(ConfigFileKind::Widgets).is_file() {
            self.save_widgets(&snapshot.widgets)?;
        }
        if !self.paths.path_for(ConfigFileKind::MachineLayout).is_file() {
            self.save_machine_layout(&snapshot.machine_layout)?;
        }
        Ok(())
    }

    /// Saves `bootstrap.toml` atomically while preserving `# comments`.
    pub fn save_bootstrap(&mut self, config: &BootstrapConfig) -> ConfigResult<blake3::Hash> {
        config.validate()?;
        let hash = self.save_typed(ConfigFileKind::Bootstrap, config)?;
        self.snapshot.bootstrap = config.clone();
        Ok(hash)
    }

    /// Saves `runtime_state.toml` atomically while preserving `# comments`.
    pub fn save_runtime_state(
        &mut self,
        config: &RuntimeStateConfig,
    ) -> ConfigResult<blake3::Hash> {
        config.validate()?;
        let hash = self.save_typed(ConfigFileKind::RuntimeState, config)?;
        self.snapshot.runtime_state = config.clone();
        Ok(hash)
    }

    /// Saves `app.toml` atomically while preserving `# comments`.
    pub fn save_app(&mut self, config: &AppConfig) -> ConfigResult<blake3::Hash> {
        config.validate()?;
        let hash = self.save_typed(ConfigFileKind::App, config)?;
        self.snapshot.app = config.clone();
        Ok(hash)
    }

    /// Saves `theme.toml` atomically while preserving `# comments`.
    pub fn save_theme(&mut self, config: &ThemeConfig) -> ConfigResult<blake3::Hash> {
        config.validate()?;
        let hash = self.save_typed(ConfigFileKind::Theme, config)?;
        self.snapshot.theme = config.clone();
        Ok(hash)
    }

    /// Saves `docks.toml` atomically while preserving `# comments`.
    pub fn save_docks(&mut self, config: &DocksConfig) -> ConfigResult<blake3::Hash> {
        config.validate()?;
        let hash = self.save_typed(ConfigFileKind::Docks, config)?;
        self.snapshot.docks = config.clone();
        Ok(hash)
    }

    /// Saves `zones-rules.toml` atomically while preserving `# comments`.
    pub fn save_zones_rules(&mut self, config: &ZonesRulesConfig) -> ConfigResult<blake3::Hash> {
        config.validate()?;
        let hash = self.save_typed(ConfigFileKind::ZonesRules, config)?;
        self.snapshot.zones_rules = config.clone();
        Ok(hash)
    }

    /// Saves `widgets.toml` atomically while preserving `# comments`.
    pub fn save_widgets(&mut self, config: &WidgetsConfig) -> ConfigResult<blake3::Hash> {
        config.validate()?;
        let hash = self.save_typed(ConfigFileKind::Widgets, config)?;
        self.snapshot.widgets = config.clone();
        Ok(hash)
    }

    /// Saves `machines/<machine_id>.toml` atomically while preserving `# comments`.
    pub fn save_machine_layout(
        &mut self,
        config: &MachineLayoutConfig,
    ) -> ConfigResult<blake3::Hash> {
        let path_hint = self.paths.machine_layout_file.display().to_string();
        config.validate(&path_hint)?;
        let hash = self.save_typed(ConfigFileKind::MachineLayout, config)?;
        self.snapshot.machine_layout = config.clone();
        Ok(hash)
    }

    /// Performs a surgical comment-preserving `toml_edit` mutation on an
    /// existing file, validates the edited result against its schema before
    /// committing, records the BLAKE3 write hash, writes atomically, and updates
    /// the in-memory snapshot.
    pub fn edit_in_place<F>(
        &mut self,
        kind: ConfigFileKind,
        mutate: F,
    ) -> ConfigResult<blake3::Hash>
    where
        F: FnOnce(&mut TomlDocumentEditor) -> ConfigResult<()>,
    {
        let path = self.paths.path_for(kind);
        let source = read_bounded_utf8(&path, MAX_CONFIG_FILE_BYTES)?;
        let mut editor = TomlDocumentEditor::parse(&path, &source)?;
        mutate(&mut editor)?;
        let rendered = editor.render();

        // Validate against the strongly typed schema before touching disk.
        self.validate_and_commit_rendered(kind, &path, &rendered)?;

        let bytes = rendered.as_bytes();
        let hash = self.write_with_hash_tracking(&path, bytes)?;
        Ok(hash)
    }

    /// Attempts to hot-reload `kind` from disk:
    /// - Returns [`ReloadOutcome::SkippedSelfWrite`] if on-disk bytes match the
    ///   last recorded BLAKE3 write hash.
    /// - Returns [`ReloadOutcome::Reloaded`] and updates the snapshot when valid.
    /// - Returns [`ReloadOutcome::ErrorPreservedPrevious`] with filename & span
    ///   diagnostics while keeping the previous last-known-good config intact.
    pub fn reload_kind(&mut self, kind: ConfigFileKind) -> ReloadOutcome {
        let path = self.paths.path_for(kind);
        let raw = match read_bounded_utf8(&path, MAX_CONFIG_FILE_BYTES) {
            Ok(text) => text,
            Err(err) => {
                return ReloadOutcome::ErrorPreservedPrevious {
                    kind,
                    diagnostic: err.to_diagnostic(&path),
                };
            }
        };

        let disk_hash = WriteHashTracker::compute_hash(raw.as_bytes());
        if self.hash_tracker.is_self_write_hash(&path, disk_hash) {
            return ReloadOutcome::SkippedSelfWrite { kind };
        }

        match self.load_from_source(kind, &path, &raw) {
            Ok((migrated, final_hash)) => ReloadOutcome::Reloaded {
                kind,
                hash: final_hash,
                migrated,
            },
            Err(err) => ReloadOutcome::ErrorPreservedPrevious {
                kind,
                diagnostic: err.to_diagnostic(&path),
            },
        }
    }

    /// Strict load of a single file (returns `Err` on syntax/validation failure).
    pub fn load_file_strict(&mut self, kind: ConfigFileKind) -> ConfigResult<()> {
        let path = self.paths.path_for(kind);
        let raw = read_bounded_utf8(&path, MAX_CONFIG_FILE_BYTES)?;
        let _ = self.load_from_source(kind, &path, &raw)?;
        Ok(())
    }

    fn save_typed<T: Serialize>(
        &self,
        kind: ConfigFileKind,
        value: &T,
    ) -> ConfigResult<blake3::Hash> {
        let path = self.paths.path_for(kind);
        let existing = if path.is_file() {
            read_bounded_utf8(&path, MAX_CONFIG_FILE_BYTES).ok()
        } else {
            None
        };
        let rendered = render_struct_preserving_comments(&path, existing.as_deref(), value)?;
        self.write_with_hash_tracking(&path, rendered.as_bytes())
    }

    fn write_with_hash_tracking(&self, path: &Path, bytes: &[u8]) -> ConfigResult<blake3::Hash> {
        let previous_hash = self.hash_tracker.last_hash(path);
        let hash = self.hash_tracker.record_write(path, bytes);
        if let Err(err) = atomic_write_bytes(path, bytes) {
            match previous_hash {
                Some(prev) => self.hash_tracker.record_hash(path, prev),
                None => self.hash_tracker.forget(path),
            }
            return Err(err);
        }
        Ok(hash)
    }

    fn load_from_source(
        &mut self,
        kind: ConfigFileKind,
        path: &Path,
        raw: &str,
    ) -> ConfigResult<(bool, blake3::Hash)> {
        let outcome = self.migrations.migrate_str(path, raw)?;
        let source_to_parse = outcome.rendered_toml.as_str();
        self.validate_and_commit_rendered(kind, path, source_to_parse)?;

        let final_hash = if outcome.migrated {
            if outcome.original_version > 0 {
                let bak_path = backup_path_for(path, outcome.original_version);
                atomic_write_bytes(&bak_path, raw.as_bytes())?;
            }
            self.write_with_hash_tracking(path, source_to_parse.as_bytes())?
        } else {
            WriteHashTracker::compute_hash(raw.as_bytes())
        };

        Ok((outcome.migrated, final_hash))
    }

    fn validate_and_commit_rendered(
        &mut self,
        kind: ConfigFileKind,
        path: &Path,
        rendered: &str,
    ) -> ConfigResult<()> {
        match kind {
            ConfigFileKind::Bootstrap => {
                let cfg: BootstrapConfig = parse_toml_typed(path, rendered)?;
                cfg.validate()?;
                self.snapshot.bootstrap = cfg;
            }
            ConfigFileKind::RuntimeState => {
                let cfg: RuntimeStateConfig = parse_toml_typed(path, rendered)?;
                cfg.validate()?;
                self.snapshot.runtime_state = cfg;
            }
            ConfigFileKind::App => {
                let cfg: AppConfig = parse_toml_typed(path, rendered)?;
                cfg.validate()?;
                self.snapshot.app = cfg;
            }
            ConfigFileKind::Theme => {
                let cfg: ThemeConfig = parse_toml_typed(path, rendered)?;
                cfg.validate()?;
                self.snapshot.theme = cfg;
            }
            ConfigFileKind::Docks => {
                let cfg: DocksConfig = parse_toml_typed(path, rendered)?;
                cfg.validate()?;
                self.snapshot.docks = cfg;
            }
            ConfigFileKind::ZonesRules => {
                let cfg: ZonesRulesConfig = parse_toml_typed(path, rendered)?;
                cfg.validate()?;
                self.snapshot.zones_rules = cfg;
            }
            ConfigFileKind::Widgets => {
                let cfg: WidgetsConfig = parse_toml_typed(path, rendered)?;
                cfg.validate()?;
                self.snapshot.widgets = cfg;
            }
            ConfigFileKind::MachineLayout => {
                let cfg: MachineLayoutConfig = parse_toml_typed(path, rendered)?;
                let path_hint = path.display().to_string();
                cfg.validate(&path_hint)?;
                self.snapshot.machine_layout = cfg;
            }
        }
        Ok(())
    }
}

fn parse_toml_typed<T: DeserializeOwned>(path: &Path, source: &str) -> ConfigResult<T> {
    toml::from_str(source).map_err(|err| ConfigError::from_toml_de(path, source, &err))
}

fn load_and_migrate<T>(
    path: &Path,
    migrations: &MigrationRegistry,
    hash_tracker: &WriteHashTracker,
    validate: fn(&T) -> ConfigResult<()>,
) -> ConfigResult<(T, bool)>
where
    T: DeserializeOwned,
{
    let raw = read_bounded_utf8(path, MAX_CONFIG_FILE_BYTES)?;
    let outcome = migrations.migrate_str(path, &raw)?;
    let parsed: T = parse_toml_typed(path, &outcome.rendered_toml)?;
    validate(&parsed)?;
    if outcome.migrated {
        if outcome.original_version > 0 {
            let bak = backup_path_for(path, outcome.original_version);
            atomic_write_bytes(&bak, raw.as_bytes())?;
        }
        let bytes = outcome.rendered_toml.as_bytes();
        let _ = hash_tracker.record_write(path, bytes);
        atomic_write_bytes(path, bytes)?;
    }
    Ok((parsed, outcome.migrated))
}
