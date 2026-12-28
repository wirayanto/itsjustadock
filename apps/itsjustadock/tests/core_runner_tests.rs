#![allow(clippy::unwrap_used, clippy::expect_used)]
//! Cross-platform Tier 1 unit & integration tests for `apps/itsjustadock` (`P0-09`).
//!
//! Runs deterministically on both Linux and Windows (`x64` & `ARM64`), verifying:
//! - Project Fluent `.ftl` (`en-US` & `id-ID`) syntax, 100% key parity, and trademark compliance
//! - CLI option parsing & validation
//! - Non-blocking daily rolling logging (5 rotated files)
//! - LIFO Emergency Cleanup Registry, nested-panic isolation, and local panic reports
//! - Lazy `ModuleRuntime` instantiation, RAII teardown, and GPU release when all modules are OFF
//! - `protocol_version = 1` IPC command dispatch, 60 Hz `PreviewPatch`, and disconnect auto-revert
//! - External TOML hot-reload & last-known-good syntax error diagnostics
//! - Hybrid Fullscreen Auto-Pause (`per_monitor` / `all_monitors`) & High Contrast OS overrides
//! - Localized System Tray menus (`en-US` & `id-ID`) & `--debug-overlay` Taffy + AccessKit frames
//! - `--features store-build` compile-out invariant (`UPDATE_CHECK_COMPILED_IN`)

use std::collections::HashMap;
use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

use ijad_config::{
    AppConfig, ConfigFileKind, ConfigPaths, ConfigSnapshot, ConfigStore, FullscreenPauseScope,
    MachineId, ModulesConfig, RuntimeStateConfig, WatchEvent, WriteHashTracker,
};
use ijad_core::{
    DpiScale, FlavourId, GenerationId, HighContrastPalette, ModuleKind, MonitorInfo, MonitorKey,
    OsAppearanceState, RectPx, ResolvedColorMode, Rgba8,
};
use ijad_flavour::ResolvedTheme;
use ijad_gfx::{DrawCommand, GpuBackendKind};
use ijad_ipc::{
    FlavourPreviewOverrides, IpcCommand, IpcEnvelope, IpcEvent, IpcMessage, PreviewPatch,
};
use ijad_win32::{
    DisplayTopologySnapshot, FullscreenChanged, FullscreenReason, HybridFullscreenReport,
    MonitorFullscreenState, TrayMenuItem, UserNotificationState,
};
use itsjustadock::bootstrap::{
    CliAction, CliOptions, EmergencyCleanupGuard, EmergencyCleanupRegistry, MAX_ROTATED_LOG_FILES,
    UPDATE_CHECK_COMPILED_IN, build_rolling_appender, runtime_state_needs_explorer_recovery,
    usage_text, version_text, write_local_panic_report,
};
use itsjustadock::i18n::{
    EN_US_FTL_SOURCES, ID_ID_FTL_SOURCES, Localizer, SupportedLocale, parse_ftl_keys,
};
use itsjustadock::runtime::{
    CoreOrchestrator, HostSideEffect, HotkeyAction, ModuleError, ModuleFactory, ModuleInitContext,
    ModuleRuntime,
};
use itsjustadock::tray::TrayAction;
use tracing::level_filters::LevelFilter;

static TEMP_DIR_SEQ: AtomicU64 = AtomicU64::new(1);

fn temp_test_dir(label: &str) -> PathBuf {
    let seq = TEMP_DIR_SEQ.fetch_add(1, Ordering::Relaxed);
    let dir = std::env::temp_dir().join(format!(
        "itsjustadock-p009-{label}-{}-{seq}",
        std::process::id()
    ));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir
}

fn sample_topology() -> DisplayTopologySnapshot {
    let mon1 = MonitorInfo {
        key: MonitorKey::new(r"\\?\DISPLAY#DELA001#1").unwrap(),
        friendly_name: "Primary 4K".to_owned(),
        is_primary: true,
        bounds_px: RectPx::from_xywh(0, 0, 3840, 2160),
        work_area_px: RectPx::from_xywh(0, 0, 3840, 2100),
        dpi: DpiScale::from_dpi(144),
    };
    let mon2 = MonitorInfo {
        key: MonitorKey::new(r"\\?\DISPLAY#LGD0002#2").unwrap(),
        friendly_name: "Secondary FHD".to_owned(),
        is_primary: false,
        bounds_px: RectPx::from_xywh(3840, 0, 1920, 1080),
        work_area_px: RectPx::from_xywh(3840, 0, 1920, 1040),
        dpi: DpiScale::STANDARD,
    };
    DisplayTopologySnapshot::from_monitors(vec![mon1, mon2])
}

#[derive(Debug, Default)]
struct SpyMetrics {
    starts: HashMap<ModuleKind, u32>,
    stops: HashMap<ModuleKind, u32>,
    theme_updates: HashMap<ModuleKind, Vec<FlavourId>>,
    fullscreen_events: HashMap<ModuleKind, Vec<bool>>,
    quick_hide_events: Vec<Option<bool>>,
}

struct SpyModuleFactory {
    metrics: Arc<Mutex<SpyMetrics>>,
    needs_gpu: bool,
}

impl SpyModuleFactory {
    fn new(needs_gpu: bool) -> (Self, Arc<Mutex<SpyMetrics>>) {
        let metrics = Arc::new(Mutex::new(SpyMetrics::default()));
        (
            Self {
                metrics: Arc::clone(&metrics),
                needs_gpu,
            },
            metrics,
        )
    }
}

impl ModuleFactory for SpyModuleFactory {
    fn create(&self, kind: ModuleKind) -> Box<dyn ModuleRuntime> {
        Box::new(SpyModule {
            kind,
            metrics: Arc::clone(&self.metrics),
            needs_gpu: self.needs_gpu,
            paused: false,
        })
    }
}

struct SpyModule {
    kind: ModuleKind,
    metrics: Arc<Mutex<SpyMetrics>>,
    needs_gpu: bool,
    paused: bool,
}

impl ModuleRuntime for SpyModule {
    fn kind(&self) -> ModuleKind {
        self.kind
    }

    fn name(&self) -> &'static str {
        match self.kind {
            ModuleKind::Dock => "spy-dock",
            ModuleKind::Zones => "spy-zones",
            ModuleKind::Widgets => "spy-widgets",
        }
    }

    fn start(&mut self, _ctx: &ModuleInitContext) -> Result<(), ModuleError> {
        let mut m = self.metrics.lock().unwrap();
        *m.starts.entry(self.kind).or_insert(0) += 1;
        Ok(())
    }

    fn stop(&mut self) {
        let mut m = self.metrics.lock().unwrap();
        *m.stops.entry(self.kind).or_insert(0) += 1;
    }

    fn on_theme_changed(&mut self, theme: &Arc<ResolvedTheme>) {
        let mut m = self.metrics.lock().unwrap();
        m.theme_updates
            .entry(self.kind)
            .or_default()
            .push(theme.flavour_id.clone());
    }

    fn on_monitors_changed(&mut self, _topology: &DisplayTopologySnapshot) {}

    fn on_fullscreen_changed(&mut self, event: &FullscreenChanged) {
        self.paused = event.active;
        let mut m = self.metrics.lock().unwrap();
        m.fullscreen_events
            .entry(self.kind)
            .or_default()
            .push(event.active);
    }

    fn on_config_reloaded(&mut self, _snapshot: &ConfigSnapshot) {}

    fn on_quick_hide(&mut self, hidden: Option<bool>) {
        let mut m = self.metrics.lock().unwrap();
        m.quick_hide_events.push(hidden);
    }

    fn needs_gpu(&self) -> bool {
        self.needs_gpu
    }

    fn is_paused_for_fullscreen(&self) -> bool {
        self.paused
    }

    fn estimated_ram_bytes(&self) -> u64 {
        if self.needs_gpu { 4 * 1024 * 1024 } else { 0 }
    }
}

#[test]
fn ftl_en_us_and_id_id_have_zero_syntax_errors_and_100_percent_key_parity() {
    assert_eq!(EN_US_FTL_SOURCES.len(), ID_ID_FTL_SOURCES.len());
    for ((en_file, en_src), (id_file, id_src)) in EN_US_FTL_SOURCES.iter().zip(ID_ID_FTL_SOURCES) {
        assert_eq!(en_file, id_file, "embedded .ftl filename order must match");

        let (en_keys, en_errs) = parse_ftl_keys(en_src);
        let (id_keys, id_errs) = parse_ftl_keys(id_src);

        assert!(
            en_errs.is_empty(),
            "syntax errors in en-US/{en_file}: {en_errs:?}"
        );
        assert!(
            id_errs.is_empty(),
            "syntax errors in id-ID/{id_file}: {id_errs:?}"
        );
        assert!(
            !en_keys.is_empty(),
            "en-US/{en_file} must define at least one message"
        );
        assert_eq!(
            en_keys, id_keys,
            "key mismatch between en-US/{en_file} and id-ID/{id_file}"
        );
    }
}

#[test]
fn ftl_bundles_contain_zero_forbidden_trademarks() {
    let forbidden = ["macos", "apple", "finder", "tahoe", "sf pro", "sf symbols"];
    for (locale, sources) in [("en-US", EN_US_FTL_SOURCES), ("id-ID", ID_ID_FTL_SOURCES)] {
        for (file, content) in sources {
            let lower = content.to_ascii_lowercase();
            for term in forbidden {
                assert!(
                    !lower.contains(term),
                    "forbidden trademark `{term}` found in {locale}/{file}"
                );
            }
        }
    }
}

#[test]
fn locale_resolution_and_switching_en_us_id_id() {
    assert_eq!(
        SupportedLocale::resolve("auto", Some("id-ID")),
        SupportedLocale::IdId
    );
    assert_eq!(
        SupportedLocale::resolve("auto", Some("id_ID")),
        SupportedLocale::IdId
    );
    assert_eq!(
        SupportedLocale::resolve("auto", Some("en-GB")),
        SupportedLocale::EnUs
    );
    assert_eq!(
        SupportedLocale::resolve("auto", Some("ja-JP")),
        SupportedLocale::EnUs
    );
    assert_eq!(
        SupportedLocale::resolve("id-ID", Some("en-US")),
        SupportedLocale::IdId
    );

    let mut l10n = Localizer::new(SupportedLocale::EnUs);
    assert_eq!(l10n.text("tray-menu-open-settings"), "Open Settings");
    assert_eq!(l10n.text("tray-menu-exit"), "Exit ItsJustADock");

    l10n.set_locale(SupportedLocale::IdId);
    assert_eq!(l10n.text("tray-menu-open-settings"), "Buka Pengaturan");
    assert_eq!(l10n.text("tray-menu-exit"), "Keluar dari ItsJustADock");
    assert_eq!(
        l10n.text("nonexistent-key-fallback"),
        "nonexistent-key-fallback"
    );
}

#[test]
fn cli_parses_all_flags_and_rejects_invalid_inputs() {
    assert_eq!(CliOptions::parse(["--help"]).unwrap(), CliAction::PrintHelp);
    assert_eq!(CliOptions::parse(["-V"]).unwrap(), CliAction::PrintVersion);
    assert!(usage_text().contains("--debug-overlay"));
    assert!(version_text().contains(env!("CARGO_PKG_VERSION")));

    let parsed = CliOptions::parse([
        "--debug-overlay",
        "--no-tray",
        "--locale=id-ID",
        "--log-level",
        "debug",
        "--config-dir",
        "/tmp/ijad-cfg",
        "--pipe",
        r"\\.\pipe\itsjustadock-test",
        "--smoke-exit-ms=250",
    ])
    .unwrap();

    match parsed {
        CliAction::Run(opts) => {
            assert!(opts.debug_overlay);
            assert!(opts.no_tray);
            assert_eq!(opts.locale.as_deref(), Some("id-ID"));
            assert_eq!(opts.log_level, LevelFilter::DEBUG);
            assert_eq!(opts.config_dir, Some(PathBuf::from("/tmp/ijad-cfg")));
            assert_eq!(
                opts.pipe_name.as_deref(),
                Some(r"\\.\pipe\itsjustadock-test")
            );
            assert_eq!(opts.smoke_exit_ms, Some(250));
        }
        other => panic!("expected CliAction::Run, got {other:?}"),
    }

    assert!(CliOptions::parse(["--unknown-flag"]).is_err());
    assert!(CliOptions::parse(["--config-dir"]).is_err());
    assert!(CliOptions::parse(["--smoke-exit-ms", "0"]).is_err());
    assert!(CliOptions::parse(["--smoke-exit-ms", "99999"]).is_err());
    assert!(CliOptions::parse(["--log-level", "verbose"]).is_err());
}

#[test]
fn rolling_logging_creates_directory_with_five_file_cap() {
    let root = temp_test_dir("logs");
    let log_dir = root.join("logs");
    assert_eq!(MAX_ROTATED_LOG_FILES, 5);

    let appender = build_rolling_appender(&log_dir).unwrap();
    assert!(log_dir.is_dir());
    drop(appender);

    let _ = fs::remove_dir_all(&root);
}

#[test]
fn emergency_cleanup_runs_lifo_once_and_isolates_nested_panics() {
    let registry = Arc::new(EmergencyCleanupRegistry::new());
    let log = Arc::new(Mutex::new(Vec::<&'static str>::new()));

    let l1 = Arc::clone(&log);
    registry.register("restore_explorer_icons", move || {
        l1.lock().unwrap().push("restore_explorer_icons");
    });

    registry.register("faulty_callback", || {
        panic!("simulated nested failure during emergency recovery");
    });

    let l3 = Arc::clone(&log);
    registry.register("flush_runtime_state", move || {
        l3.lock().unwrap().push("flush_runtime_state");
    });

    assert_eq!(registry.pending_count(), 3);
    let completed = registry.run_all();

    // LIFO order: flush_runtime_state -> faulty_callback (isolated) -> restore_explorer_icons.
    assert_eq!(
        completed,
        vec!["flush_runtime_state", "restore_explorer_icons"]
    );
    assert_eq!(
        *log.lock().unwrap(),
        vec!["flush_runtime_state", "restore_explorer_icons"]
    );
    assert_eq!(registry.pending_count(), 0);

    // Idempotent second call executes nothing.
    assert!(registry.run_all().is_empty());
}

#[test]
fn emergency_cleanup_raii_guard_unregisters_on_normal_drop() {
    let registry = Arc::new(EmergencyCleanupRegistry::new());
    let ran = Arc::new(Mutex::new(false));

    {
        let r = Arc::clone(&ran);
        let _guard =
            EmergencyCleanupGuard::register(Arc::clone(&registry), "normal_drop", move || {
                *r.lock().unwrap() = true;
            });
        assert_eq!(registry.pending_count(), 1);
    }

    assert_eq!(registry.pending_count(), 0);
    assert!(registry.run_all().is_empty());
    assert!(!*ran.lock().unwrap());
}

#[test]
fn runtime_state_explorer_recovery_flag_and_local_panic_report() {
    let root = temp_test_dir("panic-report");
    let paths = ConfigPaths::from_root_dir(&root, MachineId::new("test-pc").unwrap());
    let mut store = ConfigStore::with_paths(paths.clone());

    assert!(!runtime_state_needs_explorer_recovery(
        &paths.runtime_state_file
    ));

    store
        .save_runtime_state(&RuntimeStateConfig {
            explorer_icons_hidden_by_app: true,
            ..RuntimeStateConfig::default()
        })
        .unwrap();
    assert!(runtime_state_needs_explorer_recovery(
        &paths.runtime_state_file
    ));

    let report_path = write_local_panic_report(
        &root.join("logs"),
        "ui-sta",
        "apps/itsjustadock/src/runner.rs:42:1",
        "simulated panic",
        "frame 0: test_backtrace",
        &["restore_explorer_icons"],
    )
    .unwrap();
    let content = fs::read_to_string(&report_path).unwrap();
    assert!(content.contains("Zero-Telemetry"));
    assert!(content.contains("restore_explorer_icons"));
    assert!(content.contains("frame 0: test_backtrace"));

    let _ = fs::remove_dir_all(&root);
}

#[test]
fn lazy_module_runtime_instantiates_only_enabled_and_releases_gpu_when_all_off() {
    let root = temp_test_dir("lazy-modules");
    let paths = ConfigPaths::from_root_dir(&root, MachineId::new("lazy-pc").unwrap());
    let mut store = ConfigStore::with_paths(paths);

    // Start with all 3 modules OFF -> zero modules instantiated, zero GPU acquired.
    let all_off = AppConfig {
        modules: ModulesConfig {
            dock: false,
            zones: false,
            widgets: false,
        },
        ..AppConfig::default()
    };
    store.save_app(&all_off).unwrap();

    let (factory, metrics) = SpyModuleFactory::new(true);
    let mut orch = CoreOrchestrator::with_factory(
        store,
        OsAppearanceState::default(),
        sample_topology(),
        Some("en-US".to_owned()),
        None,
        false,
        Box::new(factory),
    );

    assert!(!orch.is_module_running(ModuleKind::Dock));
    assert!(!orch.is_module_running(ModuleKind::Zones));
    assert!(!orch.is_module_running(ModuleKind::Widgets));
    assert!(!orch.gpu_lifecycle().is_acquired());
    assert_eq!(orch.gpu_lifecycle().acquire_count(), 0);

    // Lazily enable Dock via IPC -> starts Dock and acquires GPU once.
    let replies = orch.handle_ipc_envelope(
        1,
        IpcEnvelope::command(
            10,
            IpcCommand::SetModuleEnabled {
                module: ModuleKind::Dock,
                enabled: true,
            },
        ),
        6 * 1024 * 1024,
    );
    assert!(matches!(
        replies.first().map(|e| &e.message),
        Some(IpcMessage::Event(IpcEvent::CommandAck {
            request_id: 10,
            ok: true,
            error: None
        }))
    ));
    assert!(orch.is_module_running(ModuleKind::Dock));
    assert!(!orch.is_module_running(ModuleKind::Zones));
    assert!(orch.gpu_lifecycle().is_acquired());
    assert_eq!(orch.gpu_lifecycle().acquire_count(), 1);
    assert_eq!(
        metrics.lock().unwrap().starts.get(&ModuleKind::Dock),
        Some(&1)
    );

    // Disable Dock -> stops Dock and releases GPU immediately (`FR-CORE-01`).
    let _ = orch.handle_ipc_envelope(
        1,
        IpcEnvelope::command(
            11,
            IpcCommand::SetModuleEnabled {
                module: ModuleKind::Dock,
                enabled: false,
            },
        ),
        6 * 1024 * 1024,
    );
    assert!(!orch.is_module_running(ModuleKind::Dock));
    assert!(!orch.gpu_lifecycle().is_acquired());
    assert_eq!(orch.gpu_lifecycle().release_count(), 1);
    assert_eq!(
        metrics.lock().unwrap().stops.get(&ModuleKind::Dock),
        Some(&1)
    );

    // Toggle --debug-overlay ON while all modules are OFF -> acquires GPU for HUD, then releases on OFF.
    orch.set_debug_overlay_enabled(true);
    assert!(orch.gpu_lifecycle().is_acquired());
    assert_eq!(orch.gpu_lifecycle().acquire_count(), 2);
    orch.set_debug_overlay_enabled(false);
    assert!(!orch.gpu_lifecycle().is_acquired());
    assert_eq!(orch.gpu_lifecycle().release_count(), 2);

    let _ = fs::remove_dir_all(&root);
}

#[test]
fn ipc_commands_snapshot_preview_patch_and_auto_revert_on_disconnect() {
    let root = temp_test_dir("ipc-preview");
    let paths = ConfigPaths::from_root_dir(&root, MachineId::new("ipc-pc").unwrap());
    let mut store = ConfigStore::with_paths(paths);
    store.ensure_default_files().unwrap();

    let mut orch = CoreOrchestrator::new(
        store,
        OsAppearanceState::default(),
        sample_topology(),
        Some("en-US".to_owned()),
        None,
        false,
    );

    // 1. RequestStateSnapshot returns full validated snapshot.
    let snap_replies = orch.handle_ipc_envelope(
        7,
        IpcEnvelope::command(1, IpcCommand::RequestStateSnapshot),
        5 * 1024 * 1024,
    );
    assert_eq!(snap_replies.len(), 1);
    match &snap_replies[0].message {
        IpcMessage::StateSnapshot(snap) => {
            snap.validate().unwrap();
            assert_eq!(snap.active_flavour, FlavourId::fluent());
            assert_eq!(snap.monitors.len(), 2);
            assert_eq!(snap.installed_flavours.len(), 4);
            assert!(!snap.preview_active);
            assert_eq!(snap.core_private_working_set_bytes, 5 * 1024 * 1024);
        }
        other => panic!("expected StateSnapshot, got {other:?}"),
    }

    // 2. Apply ephemeral PreviewPatch for Glass + Auto De-Float without touching app.toml on disk.
    let patch = PreviewPatch::Flavour {
        active_flavour: Some(FlavourId::glass()),
        scope: None,
        dock_id: None,
        overrides: FlavourPreviewOverrides {
            blur_radius: Some(24.0),
            auto_defloat: Some(true),
            ..FlavourPreviewOverrides::default()
        },
    };
    let _ = orch.handle_ipc_envelope(7, IpcEnvelope::preview_patch(2, patch), 0);
    assert!(orch.preview_active());
    assert_eq!(orch.resolved_theme().flavour_id, FlavourId::glass());
    assert!(orch.resolved_theme().material.auto_defloat);
    assert_eq!(
        orch.store().snapshot().app.active_flavour,
        FlavourId::fluent()
    );

    // 3. Disconnecting a DIFFERENT session does not revert session 7's preview.
    orch.on_ipc_session_disconnected(99);
    assert!(orch.preview_active());

    // 4. Disconnecting session 7 automatically reverts preview back to Fluent!
    orch.on_ipc_session_disconnected(7);
    assert!(!orch.preview_active());
    assert_eq!(orch.resolved_theme().flavour_id, FlavourId::fluent());
    let events = orch.drain_outbound_events();
    assert!(
        events
            .iter()
            .any(|e| matches!(e, IpcEvent::PreviewReverted { .. }))
    );

    // 5. Commit Breeze permanently via SetActiveFlavour, PinToDock, CreateFolderPortal, FocusSettings, Shutdown.
    let _ = orch.handle_ipc_envelope(
        8,
        IpcEnvelope::command(
            3,
            IpcCommand::SetActiveFlavour {
                flavour_id: FlavourId::breeze(),
            },
        ),
        0,
    );
    assert_eq!(orch.resolved_theme().flavour_id, FlavourId::breeze());
    assert_eq!(
        orch.store().snapshot().app.active_flavour,
        FlavourId::breeze()
    );

    let _ = orch.handle_ipc_envelope(
        8,
        IpcEnvelope::command(
            4,
            IpcCommand::PinToDock {
                dock_id: None,
                path: r"C:\Windows\notepad.exe".to_owned(),
            },
        ),
        0,
    );
    assert_eq!(orch.store().snapshot().docks.docks[0].items.len(), 1);

    let _ = orch.handle_ipc_envelope(
        8,
        IpcEnvelope::command(
            5,
            IpcCommand::CreateFolderPortal {
                path: r"C:\Projects".to_owned(),
                title: Some("Work".to_owned()),
            },
        ),
        0,
    );
    assert!(
        orch.store()
            .snapshot()
            .zones_rules
            .zones
            .iter()
            .any(|z| z.title == "Work")
    );

    let _ = orch.handle_ipc_envelope(
        8,
        IpcEnvelope::command(
            6,
            IpcCommand::FocusSettings {
                page: Some("appearance".to_owned()),
            },
        ),
        0,
    );
    let _ = orch.handle_ipc_envelope(8, IpcEnvelope::command(7, IpcCommand::Shutdown), 0);
    assert!(orch.shutdown_requested());
    let effects = orch.drain_side_effects();
    assert!(effects.contains(&HostSideEffect::LaunchSettings {
        page: Some("appearance".to_owned())
    }));
    assert!(effects.contains(&HostSideEffect::RequestShutdown));

    let _ = fs::remove_dir_all(&root);
}

#[test]
fn config_watch_external_reload_and_invalid_toml_preserves_last_known_good() {
    let root = temp_test_dir("hot-reload");
    let paths = ConfigPaths::from_root_dir(&root, MachineId::new("watch-pc").unwrap());
    let mut store = ConfigStore::with_paths(paths.clone());
    store.ensure_default_files().unwrap();

    let mut orch = CoreOrchestrator::new(
        store,
        OsAppearanceState::default(),
        sample_topology(),
        Some("en-US".to_owned()),
        None,
        false,
    );
    assert_eq!(orch.localizer().locale(), SupportedLocale::EnUs);
    assert_eq!(orch.resolved_theme().flavour_id, FlavourId::fluent());

    // Simulate an external edit to app.toml switching locale to id-ID and flavour to adwaita.
    let app_path = paths.path_for(ConfigFileKind::App);
    let updated_toml = r#"
schema_version = 1
locale = "id-ID"
active_flavour = "adwaita"
color_mode = "dark"
"#;
    fs::write(&app_path, updated_toml).unwrap();
    let hash = WriteHashTracker::compute_hash(updated_toml.as_bytes());
    orch.handle_config_watch_event(WatchEvent::ExternalChange {
        kind: ConfigFileKind::App,
        path: app_path.clone(),
        hash,
    });

    assert_eq!(orch.localizer().locale(), SupportedLocale::IdId);
    assert_eq!(orch.resolved_theme().flavour_id, FlavourId::adwaita());

    // Now write invalid TOML -> must keep Adwaita + id-ID and emit localized ConfigError diagnostic.
    let broken_toml = "schema_version = 1\nactive_flavour = [invalid\n";
    fs::write(&app_path, broken_toml).unwrap();
    orch.handle_config_watch_event(WatchEvent::ExternalChange {
        kind: ConfigFileKind::App,
        path: app_path,
        hash: WriteHashTracker::compute_hash(broken_toml.as_bytes()),
    });

    assert_eq!(orch.resolved_theme().flavour_id, FlavourId::adwaita());
    assert_eq!(orch.localizer().locale(), SupportedLocale::IdId);
    assert!(
        orch.last_diagnostic()
            .is_some_and(|msg| msg.contains("app.toml"))
    );
    let events = orch.drain_outbound_events();
    assert!(events.iter().any(|e| matches!(
        e,
        IpcEvent::ConfigError { file, line: Some(_), .. } if file == "app.toml"
    )));

    let _ = fs::remove_dir_all(&root);
}

#[test]
fn fullscreen_per_monitor_all_monitors_and_os_high_contrast_cascade() {
    let root = temp_test_dir("fullscreen-hc");
    let paths = ConfigPaths::from_root_dir(&root, MachineId::new("fs-pc").unwrap());
    let mut store = ConfigStore::with_paths(paths);
    let mut app = AppConfig::default();
    app.fullscreen_pause.scope = FullscreenPauseScope::AllMonitors;
    store.save_app(&app).unwrap();

    let topo = sample_topology();
    let mon1_key = topo.monitors[0].key.clone();
    let (factory, metrics) = SpyModuleFactory::new(false);
    let mut orch = CoreOrchestrator::with_factory(
        store,
        OsAppearanceState::default(),
        topo,
        Some("id-ID".to_owned()),
        None,
        false,
        Box::new(factory),
    );

    // Trigger fullscreen on monitor 1 -> AllMonitors scope pauses active modules and updates tooltip.
    let fs_report = HybridFullscreenReport {
        notification_state: UserNotificationState::RunningD3dFullScreen,
        per_monitor: vec![MonitorFullscreenState {
            monitor_key: mon1_key.clone(),
            active: true,
            reason: FullscreenReason::UserNotificationState,
            trigger_window: None,
        }],
    };
    let transitions = orch.handle_fullscreen_report(&fs_report);
    assert_eq!(transitions.len(), 2);
    assert!(orch.is_fullscreen_paused());
    assert!(orch.tray_tooltip().contains("Dijeda"));
    assert_eq!(
        metrics
            .lock()
            .unwrap()
            .fullscreen_events
            .get(&ModuleKind::Dock),
        Some(&vec![true, true])
    );

    // Exit fullscreen -> resumes cleanly.
    let clear_report = HybridFullscreenReport {
        notification_state: UserNotificationState::AcceptsNotifications,
        per_monitor: vec![MonitorFullscreenState {
            monitor_key: mon1_key,
            active: false,
            reason: FullscreenReason::None,
            trigger_window: None,
        }],
    };
    let _ = orch.handle_fullscreen_report(&clear_report);
    assert!(!orch.is_fullscreen_paused());

    // Reactive OS High Contrast forces blur = 0.0, specular_rim = false, border = 2.0 DIP.
    let hc_state = OsAppearanceState {
        color_mode: ResolvedColorMode::Dark,
        accent_color: Rgba8::rgb(255, 255, 0),
        high_contrast: true,
        high_contrast_palette: Some(HighContrastPalette::default()),
        reduced_motion: true,
        transparency_enabled: false,
        battery_saver: false,
    };
    assert!(orch.handle_os_appearance_change(hc_state));
    assert!(orch.resolved_theme().accessibility.high_contrast);
    assert_eq!(orch.resolved_theme().material.blur_radius, 0.0);
    assert!(!orch.resolved_theme().material.specular_rim);
    assert_eq!(orch.resolved_theme().geometry.border_width, 2.0);

    let _ = fs::remove_dir_all(&root);
}

#[test]
fn tray_action_round_trip_hotkeys_and_localized_menus() {
    let all_actions = [
        TrayAction::ToggleModule(ModuleKind::Dock),
        TrayAction::ToggleModule(ModuleKind::Zones),
        TrayAction::ToggleModule(ModuleKind::Widgets),
        TrayAction::SelectFlavour(FlavourId::fluent()),
        TrayAction::SelectFlavour(FlavourId::glass()),
        TrayAction::SelectFlavour(FlavourId::adwaita()),
        TrayAction::SelectFlavour(FlavourId::breeze()),
        TrayAction::QuickHideZones,
        TrayAction::ReloadConfig,
        TrayAction::ToggleDebugOverlay,
        TrayAction::OpenConfigFolder,
        TrayAction::OpenLogsFolder,
        TrayAction::OpenSettings,
        TrayAction::Exit,
    ];
    for action in all_actions {
        let id = action.command_id().expect("builtin action has command id");
        assert_eq!(TrayAction::from_command_id(id), Some(action));
    }
    assert_eq!(TrayAction::from_command_id(999), None);

    let root = temp_test_dir("tray-menus");
    let paths = ConfigPaths::from_root_dir(&root, MachineId::new("tray-pc").unwrap());
    let store = ConfigStore::with_paths(paths);
    let mut orch = CoreOrchestrator::new(
        store,
        OsAppearanceState::default(),
        sample_topology(),
        Some("en-US".to_owned()),
        None,
        false,
    );

    let en_menu = orch.build_tray_menu();
    assert_eq!(TrayMenuItem::count_actions(&en_menu), 14);
    assert!(en_menu.iter().any(|item| matches!(
        item,
        TrayMenuItem::Action { label, .. } if label == "Open Settings"
    )));

    // Hotkey actions dispatch cleanly.
    orch.handle_hotkey_action(HotkeyAction::OpenSettings);
    assert!(
        orch.drain_side_effects()
            .contains(&HostSideEffect::LaunchSettings { page: None })
    );

    let _ = fs::remove_dir_all(&root);
}

#[test]
fn debug_overlay_scene_contains_taffy_wireframes_tabular_numerals_and_a11y_tree() {
    let root = temp_test_dir("debug-hud");
    let paths = ConfigPaths::from_root_dir(&root, MachineId::new("hud-pc").unwrap());
    let store = ConfigStore::with_paths(paths);

    for locale in ["en-US", "id-ID"] {
        let orch = CoreOrchestrator::new(
            ConfigStore::with_paths(store.paths().clone()),
            OsAppearanceState::default(),
            sample_topology(),
            Some(locale.to_owned()),
            Some(locale.to_owned()),
            true,
        );
        let frame = orch.build_debug_overlay_frame(
            6.94,
            144.0,
            Some(GenerationId(2)),
            Some(GpuBackendKind::Warp),
            92,
            6 * 1024 * 1024,
        );

        // Must attach live Taffy wireframe layout snapshot.
        assert!(frame.scene.debug_layout.is_some());
        assert!(!frame.scene.debug_overlay_commands().is_empty());

        // Must use OpenType tabular numerals (`tnum`) for telemetry rows.
        assert!(frame.scene.commands.iter().any(|cmd| matches!(
            cmd,
            DrawCommand::DrawText { style, .. } if style.tabular_numerals
        )));

        // Must emit a valid AccessKit tree update with root + metric label nodes.
        let update = frame.a11y.to_tree_update(DpiScale::STANDARD);
        assert!(update.nodes.len() >= 10);
        assert_eq!(frame.lines.len(), 8);
    }

    let _ = fs::remove_dir_all(&root);
}

#[test]
fn store_build_feature_flag_compiles_out_update_check() {
    assert_eq!(UPDATE_CHECK_COMPILED_IN, !cfg!(feature = "store-build"));
}
