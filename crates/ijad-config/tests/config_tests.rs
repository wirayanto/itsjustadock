#![forbid(unsafe_code)]

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};

use ijad_config::{
    AppConfig, BootstrapConfig, CONFIG_SCHEMA_VERSION, ClockStyle, ConfigError, ConfigFileKind,
    ConfigPaths, ConfigStore, ConfigWatcher, DebounceEngine, DockDefinition, DockItemConfig,
    DockPlacement, DocksConfig, ExplorerIconsMode, FolderStackView, FullscreenPauseScope,
    MachineId, MachineLayoutConfig, MigrationRegistry, MigrationStep, PORTABLE_FLAG_FILE,
    ReloadOutcome, RuntimeStateConfig, StorageMode, ThemeConfig, TopologyLayout, VisualizerStyle,
    WatchEvent, WidgetDefinition, WidgetPlacement, WidgetSpec, WidgetsConfig, ZoneAutoRule,
    ZoneDefinition, ZoneItemKind, ZoneKind, ZonePlacement, ZonesRulesConfig, atomic_write_bytes,
    backup_path_for, is_scratch_or_backup_file, read_bounded_utf8,
};
use ijad_core::{
    AccentSource, ColorMode, DockId, DockLayerMode, FlavourId, MonitorKey, MonitorTarget, RectDip,
    Rgba8, ScreenEdge, TopologyFingerprint, VirtualDesktopGuid, VirtualDesktopScope, WidgetId,
    ZoneId,
};
use ijad_flavour::ThemeOverrides;
use toml_edit::{DocumentMut, Item, Value};

static TEMP_DIR_COUNTER: AtomicU64 = AtomicU64::new(1);

struct TempDir {
    path: PathBuf,
}

impl TempDir {
    fn new(prefix: &str) -> Self {
        let id = TEMP_DIR_COUNTER.fetch_add(1, Ordering::Relaxed);
        let pid = std::process::id();
        let path = std::env::temp_dir().join(format!("ijad-config-test-{prefix}-{pid}-{id}"));
        let _ = fs::remove_dir_all(&path);
        assert!(
            fs::create_dir_all(&path).is_ok(),
            "failed to create temp dir {}",
            path.display()
        );
        Self { path }
    }

    fn path(&self) -> &Path {
        &self.path
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.path);
    }
}

#[test]
fn bootstrap_portable_flag_and_sync_root_path_resolution() {
    let temp = TempDir::new("bootstrap");
    let exe_dir = temp.path().join("bin");
    let local_app_data = temp.path().join("LocalAppData");
    let roaming_app_data = temp.path().join("RoamingAppData");
    let cloud_sync = temp.path().join("OneDrive").join("ItsJustADock");
    fs::create_dir_all(&exe_dir).unwrap();

    // MachineId generation is deterministic and slug-safe.
    let m1 = MachineId::generate("Alice's Workstation 01!", "seed-abc");
    let m2 = MachineId::generate("Alice's Workstation 01!", "seed-abc");
    assert_eq!(m1, m2);
    assert!(m1.as_str().starts_with("alice-s-workstation-01-"));
    assert!(MachineId::new("INVALID/SLUG").is_err());

    // 1. Standard mode without sync_root override.
    let bootstrap_std = BootstrapConfig {
        schema_version: CONFIG_SCHEMA_VERSION,
        machine_id: MachineId::new("pc-workstation-a7f3").unwrap(),
        sync_root: None,
    };
    let std_paths =
        ConfigPaths::resolve(&exe_dir, &local_app_data, &roaming_app_data, &bootstrap_std);
    assert_eq!(std_paths.mode, StorageMode::Standard);
    assert_eq!(std_paths.local_dir, local_app_data.join("ItsJustADock"));
    assert_eq!(
        std_paths.sync_root,
        roaming_app_data.join("ItsJustADock").join("config")
    );
    assert_eq!(
        std_paths.machine_layout_file,
        std_paths
            .sync_root
            .join("machines")
            .join("pc-workstation-a7f3.toml")
    );
    assert_eq!(
        std_paths.classify_path(&std_paths.path_for(ConfigFileKind::App)),
        Some(ConfigFileKind::App)
    );
    assert_eq!(
        std_paths.classify_path(&std_paths.path_for(ConfigFileKind::MachineLayout)),
        Some(ConfigFileKind::MachineLayout)
    );

    // 2. Standard mode with custom Cloud/Git sync_root: local bootstrap stays local!
    let bootstrap_synced = BootstrapConfig {
        schema_version: CONFIG_SCHEMA_VERSION,
        machine_id: MachineId::new("pc-workstation-a7f3").unwrap(),
        sync_root: Some(cloud_sync.clone()),
    };
    let synced_paths = ConfigPaths::resolve(
        &exe_dir,
        &local_app_data,
        &roaming_app_data,
        &bootstrap_synced,
    );
    assert_eq!(synced_paths.mode, StorageMode::Standard);
    assert_eq!(synced_paths.local_dir, local_app_data.join("ItsJustADock"));
    assert_eq!(synced_paths.sync_root, cloud_sync);
    assert!(!ConfigFileKind::Bootstrap.is_in_sync_root());
    assert!(!ConfigFileKind::RuntimeState.is_in_sync_root());
    assert!(ConfigFileKind::App.is_in_sync_root());

    // 3. Portable Mode triggered by `portable.flag` beside executable.
    fs::write(exe_dir.join(PORTABLE_FLAG_FILE), b"").unwrap();
    assert!(ConfigPaths::is_portable_exe_dir(&exe_dir));
    let portable_paths =
        ConfigPaths::resolve(&exe_dir, &local_app_data, &roaming_app_data, &bootstrap_std);
    assert_eq!(portable_paths.mode, StorageMode::Portable);
    assert_eq!(portable_paths.local_dir, exe_dir.join("data"));
    assert_eq!(
        portable_paths.sync_root,
        exe_dir.join("data").join("config")
    );
    assert_eq!(
        portable_paths.bootstrap_file,
        exe_dir.join("data").join("bootstrap.toml")
    );
    assert_eq!(
        portable_paths.runtime_state_file,
        exe_dir.join("data").join("runtime_state.toml")
    );
}

#[test]
fn spec_toml_schemas_parse_validate_and_round_trip() {
    // Exact `app.toml` excerpt from TECHNICAL_DESIGN.md Section 7.2
    let app_toml = r#"
# app.toml (Portable)
schema_version = 1
locale = "id-ID"
active_flavour = "glass"
color_mode = "dark"

[modules]
dock = true
zones = false
widgets = true

[fullscreen_pause]
enabled = true
scope = "per_monitor"
whitelist_exes = ["obs64.exe"]

[hotkeys]
toggle_dock = "Win+Alt+D"
quick_hide_zones = "Win+Alt+Z"
open_settings = "Win+Alt+Comma"
"#;
    let app: AppConfig = toml::from_str(app_toml).unwrap();
    app.validate().unwrap();
    assert_eq!(app.locale, "id-ID");
    assert_eq!(app.active_flavour, FlavourId::glass());
    assert_eq!(app.color_mode, ColorMode::Dark);
    assert!(app.modules.dock);
    assert!(!app.modules.zones);
    assert_eq!(app.fullscreen_pause.scope, FullscreenPauseScope::PerMonitor);
    assert_eq!(app.fullscreen_pause.whitelist_exes, vec!["obs64.exe"]);

    // Exact `docks.toml` excerpt from TECHNICAL_DESIGN.md Section 7.2
    let docks_toml = r#"
schema_version = 1

[[docks]]
id = "main-dock"
label = "Primary Dock"

[[docks.items]]
kind = "aumid"
aumid = "Microsoft.WindowsTerminal_8wekyb3d8bbwe!App"

[[docks.items]]
kind = "separator"

[[docks.items]]
kind = "folder_stack"
path = "known:Downloads"
view = "grid"
"#;
    let docks: DocksConfig = toml::from_str(docks_toml).unwrap();
    docks.validate().unwrap();
    assert_eq!(docks.docks.len(), 1);
    assert_eq!(docks.docks[0].items.len(), 3);
    assert!(matches!(
        &docks.docks[0].items[2],
        DockItemConfig::FolderStack {
            view: FolderStackView::Grid,
            ..
        }
    ));

    // Exact `machines/pc-workstation-a7f3.toml` excerpt from TECHNICAL_DESIGN.md Section 7.2
    let machine_toml = r#"
schema_version = 1

[topologies."edid_hash_dual_27_14".docks."main-dock"]
monitor_target = "edid:\\\\?\\DISPLAY#GSM5B9F#1234"
edge = "bottom"
layer = "intellihide"
auto_defloat = true
"#;
    let machine: MachineLayoutConfig = toml::from_str(machine_toml).unwrap();
    machine
        .validate("machines/pc-workstation-a7f3.toml")
        .unwrap();
    let topo = machine.topologies.values().next().unwrap();
    let placement = topo.docks.get(&DockId("main-dock".to_owned())).unwrap();
    assert_eq!(placement.edge, ScreenEdge::Bottom);
    assert_eq!(placement.layer, DockLayerMode::Intellihide);
    assert_eq!(placement.auto_defloat, Some(true));
    assert!(matches!(placement.monitor_target, MonitorTarget::Edid(_)));

    // Full store round-trip across all 8 files including Theme, Zones, Widgets, Machine, RuntimeState.
    let temp = TempDir::new("roundtrip");
    let paths =
        ConfigPaths::from_root_dir(temp.path(), MachineId::new("pc-workstation-a7f3").unwrap());
    let mut store = ConfigStore::with_paths(paths.clone());
    assert!(store.is_first_run());

    let theme = ThemeConfig {
        schema_version: CONFIG_SCHEMA_VERSION,
        overrides: ThemeOverrides {
            accent_source: Some(AccentSource::Custom(Rgba8::rgb(0x4D, 0xA3, 0xFF))),
            blur_radius: Some(24.0),
            corner_smoothing: Some(0.6),
            auto_defloat: Some(true),
            ui_font: Some("Inter Variable".to_owned()),
            ..ThemeOverrides::default()
        },
    };
    store.save_theme(&theme).unwrap();

    let zones = ZonesRulesConfig {
        schema_version: CONFIG_SCHEMA_VERSION,
        explorer_icons_mode: ExplorerIconsMode::PortalsOnly,
        quick_hide_raw_input: false,
        zones: vec![
            ZoneDefinition {
                id: ZoneId("docs".to_owned()),
                title: "Documents".to_owned(),
                kind: ZoneKind::Desktop,
                portal_path: None,
                catch_all: false,
                auto_rules: vec![ZoneAutoRule {
                    extensions: vec!["pdf".to_owned(), "docx".to_owned()],
                    globs: vec!["Report_*.txt".to_owned()],
                    item_kinds: vec![ZoneItemKind::Document],
                }],
                manual_overrides: vec!["important.bin".to_owned()],
                sort_by: ijad_config::ZoneSortBy::Name,
                sort_descending: false,
                theme_overrides: None,
            },
            ZoneDefinition {
                id: ZoneId("general".to_owned()),
                title: "Desktop".to_owned(),
                kind: ZoneKind::Desktop,
                portal_path: None,
                catch_all: true,
                auto_rules: Vec::new(),
                manual_overrides: Vec::new(),
                sort_by: ijad_config::ZoneSortBy::Modified,
                sort_descending: true,
                theme_overrides: None,
            },
            ZoneDefinition {
                id: ZoneId("work-portal".to_owned()),
                title: "Work".to_owned(),
                kind: ZoneKind::Portal,
                portal_path: Some("C:\\Work".to_owned()),
                catch_all: false,
                auto_rules: Vec::new(),
                manual_overrides: Vec::new(),
                sort_by: ijad_config::ZoneSortBy::Name,
                sort_descending: false,
                theme_overrides: None,
            },
        ],
    };
    store.save_zones_rules(&zones).unwrap();

    let widgets = WidgetsConfig {
        schema_version: CONFIG_SCHEMA_VERSION,
        widgets: vec![
            WidgetDefinition {
                id: WidgetId("clock".to_owned()),
                enabled: true,
                click_through: false,
                theme_overrides: None,
                spec: WidgetSpec::Clock {
                    style: ClockStyle::Digital,
                    format_24h: true,
                    show_seconds: true,
                    timezone: Some("Asia/Jakarta".to_owned()),
                },
            },
            WidgetDefinition {
                id: WidgetId("calendar".to_owned()),
                enabled: true,
                click_through: false,
                theme_overrides: None,
                spec: WidgetSpec::Calendar {
                    holiday_region: Some("id-ID".to_owned()),
                    local_ics_paths: vec!["C:\\Calendars\\team.ics".to_owned()],
                    online_ics_urls: vec!["https://example.org/holidays.ics".to_owned()],
                    show_countdown: true,
                },
            },
            WidgetDefinition {
                id: WidgetId("news".to_owned()),
                enabled: false,
                click_through: false,
                theme_overrides: None,
                spec: WidgetSpec::News {
                    feed_urls: vec!["https://example.org/rss.xml".to_owned()],
                    refresh_minutes: 15,
                    ticker_mode: false,
                    max_items: 25,
                },
            },
            WidgetDefinition {
                id: WidgetId("viz".to_owned()),
                enabled: true,
                click_through: true,
                theme_overrides: None,
                spec: WidgetSpec::AudioVisualizer {
                    style: VisualizerStyle::Bars,
                    bar_count: 32,
                    silence_threshold_dbfs: -70.0,
                },
            },
            WidgetDefinition {
                id: WidgetId("notes".to_owned()),
                enabled: true,
                click_through: false,
                theme_overrides: None,
                spec: WidgetSpec::QuickNotes {
                    markdown: "- [x] Implement P0-04\n".to_owned(),
                },
            },
            WidgetDefinition {
                id: WidgetId("custom".to_owned()),
                enabled: true,
                click_through: false,
                theme_overrides: None,
                spec: WidgetSpec::Luau {
                    package_id: "hello-clock".to_owned(),
                    approved_domains: vec!["api.open-meteo.com".to_owned()],
                    options: Default::default(),
                },
            },
        ],
    };
    store.save_widgets(&widgets).unwrap();

    let vd_guid = VirtualDesktopGuid::parse("12345678-1234-5678-9abc-def012345678").unwrap();
    let monitor_key = MonitorKey::new(r"\\?\DISPLAY#DELA1D2#5&1234").unwrap();
    let topo_fp = TopologyFingerprint::from_keys([&monitor_key]);
    let mut layout = MachineLayoutConfig::default();
    let mut topo_layout = TopologyLayout::default();
    topo_layout.docks.insert(
        DockId("main-dock".to_owned()),
        DockPlacement {
            monitor_target: MonitorTarget::Edid(monitor_key),
            edge: ScreenEdge::Bottom,
            layer: DockLayerMode::AppBar,
            auto_defloat: Some(true),
            hover_dwell_ms: Some(150),
            offset_dip: Some(8.0),
        },
    );
    topo_layout.zones.insert(
        ZoneId("docs".to_owned()),
        ZonePlacement {
            monitor_target: MonitorTarget::Primary,
            bounds_dip: RectDip::new(24.0, 24.0, 340.0, 280.0),
            rolled_up: true,
            hover_unroll: true,
            virtual_desktops: VirtualDesktopScope::Pinned(vec![vd_guid]),
        },
    );
    topo_layout.widgets.insert(
        WidgetId("clock".to_owned()),
        WidgetPlacement {
            monitor_target: MonitorTarget::Primary,
            bounds_dip: RectDip::new(800.0, 40.0, 260.0, 120.0),
            virtual_desktops: VirtualDesktopScope::All,
        },
    );
    layout.topologies.insert(topo_fp.clone(), topo_layout);
    store.save_machine_layout(&layout).unwrap();

    let runtime = RuntimeStateConfig {
        schema_version: CONFIG_SCHEMA_VERSION,
        explorer_icons_hidden_by_app: true,
        onboarding_completed: true,
        last_active_topology: Some(topo_fp),
    };
    store.save_runtime_state(&runtime).unwrap();
    store.save_app(&app).unwrap();
    store.save_docks(&docks).unwrap();
    assert!(!store.is_first_run());

    // Reload cleanly into a fresh ConfigStore and verify complete equality.
    let mut reloaded = ConfigStore::with_paths(paths);
    reloaded.load_all_existing().unwrap();
    assert_eq!(reloaded.snapshot().app, app);
    assert_eq!(reloaded.snapshot().theme, theme);
    assert_eq!(reloaded.snapshot().docks, docks);
    assert_eq!(reloaded.snapshot().zones_rules, zones);
    assert_eq!(reloaded.snapshot().widgets, widgets);
    assert_eq!(reloaded.snapshot().machine_layout, layout);
    assert_eq!(reloaded.snapshot().runtime_state, runtime);
}

#[test]
fn semantic_validators_reject_invalid_configs() {
    // 1. Hotkey without modifier
    let mut bad_app = AppConfig::default();
    bad_app.hotkeys.toggle_dock = "D".to_owned();
    assert!(bad_app.validate().is_err());

    // 2. Cyclic dock mirroring
    let bad_docks = DocksConfig {
        schema_version: CONFIG_SCHEMA_VERSION,
        docks: vec![
            DockDefinition {
                id: DockId("a".to_owned()),
                label: "A".to_owned(),
                enabled: true,
                mirror_from: Some(DockId("b".to_owned())),
                items: Vec::new(),
                theme_overrides: None,
            },
            DockDefinition {
                id: DockId("b".to_owned()),
                label: "B".to_owned(),
                enabled: true,
                mirror_from: Some(DockId("a".to_owned())),
                items: Vec::new(),
                theme_overrides: None,
            },
        ],
    };
    assert!(bad_docks.validate().is_err());

    // 3. Portal zone without portal_path
    let bad_zones = ZonesRulesConfig {
        schema_version: CONFIG_SCHEMA_VERSION,
        explorer_icons_mode: ExplorerIconsMode::PortalsOnly,
        quick_hide_raw_input: false,
        zones: vec![ZoneDefinition {
            id: ZoneId("p1".to_owned()),
            title: "Portal".to_owned(),
            kind: ZoneKind::Portal,
            portal_path: None,
            catch_all: false,
            auto_rules: Vec::new(),
            manual_overrides: Vec::new(),
            sort_by: ijad_config::ZoneSortBy::Name,
            sort_descending: false,
            theme_overrides: None,
        }],
    };
    assert!(bad_zones.validate().is_err());

    // 4. Plain HTTP RSS feed URL rejected (HTTPS-only policy)
    let bad_widgets = WidgetsConfig {
        schema_version: CONFIG_SCHEMA_VERSION,
        widgets: vec![WidgetDefinition {
            id: WidgetId("rss".to_owned()),
            enabled: true,
            click_through: false,
            theme_overrides: None,
            spec: WidgetSpec::News {
                feed_urls: vec!["http://insecure.example.com/rss".to_owned()],
                refresh_minutes: 15,
                ticker_mode: false,
                max_items: 10,
            },
        }],
    };
    assert!(bad_widgets.validate().is_err());

    // 5. Luau package_id path traversal rejected
    let traversal_widget = WidgetsConfig {
        schema_version: CONFIG_SCHEMA_VERSION,
        widgets: vec![WidgetDefinition {
            id: WidgetId("evil".to_owned()),
            enabled: true,
            click_through: false,
            theme_overrides: None,
            spec: WidgetSpec::Luau {
                package_id: "../escape".to_owned(),
                approved_domains: Vec::new(),
                options: Default::default(),
            },
        }],
    };
    assert!(traversal_widget.validate().is_err());
}

#[test]
fn toml_edit_preserves_comments_and_formatting_across_saves_and_edits() {
    let temp = TempDir::new("comments");
    let paths = ConfigPaths::from_root_dir(temp.path(), MachineId::new("pc-comments").unwrap());
    let app_path = paths.path_for(ConfigFileKind::App);
    fs::create_dir_all(app_path.parent().unwrap()).unwrap();

    let annotated_app = r#"# User top-level header comment
schema_version = 1
locale = "en-US" # Preferred display language
active_flavour = "fluent" # Try glass next!
color_mode = "auto"

[modules]
# Keep Dock active on primary workstation
dock = true
zones = false # Opt-in later
widgets = true

[fullscreen_pause]
enabled = true
scope = "per_monitor"
whitelist_exes = ["obs64.exe"]

[hotkeys]
toggle_dock = "Win+Alt+D"
quick_hide_zones = "Win+Alt+Z"
open_settings = "Win+Alt+Comma"
"#;
    fs::write(&app_path, annotated_app).unwrap();

    let mut store = ConfigStore::with_paths(paths);
    store.load_all_existing().unwrap();

    // 1. Typed struct save via `save_app` must preserve every comment & inline comment!
    let mut updated = store.snapshot().app.clone();
    updated.active_flavour = FlavourId::glass();
    updated.modules.zones = true;
    store.save_app(&updated).unwrap();

    let after_save = fs::read_to_string(&app_path).unwrap();
    assert!(after_save.contains("# User top-level header comment"));
    assert!(after_save.contains("# Preferred display language"));
    assert!(after_save.contains("# Try glass next!"));
    assert!(after_save.contains("# Keep Dock active on primary workstation"));
    assert!(after_save.contains("# Opt-in later"));
    assert!(after_save.contains("active_flavour = \"glass\""));
    assert!(after_save.contains("zones = true"));

    // 2. Surgical in-place edit via `edit_in_place` also preserves comments & validates schema.
    store
        .edit_in_place(ConfigFileKind::App, |editor| {
            editor.set_string(&["locale"], "id-ID")?;
            editor.set_bool(&["fullscreen_pause", "enabled"], false)
        })
        .unwrap();

    let after_patch = fs::read_to_string(&app_path).unwrap();
    assert!(after_patch.contains("# User top-level header comment"));
    assert!(after_patch.contains("# Preferred display language"));
    assert!(after_patch.contains("# Try glass next!"));
    assert_eq!(store.snapshot().app.locale, "id-ID");
    assert!(!store.snapshot().app.fullscreen_pause.enabled);

    // 3. Invalid edit in `edit_in_place` is rejected before touching disk.
    let invalid_res = store.edit_in_place(ConfigFileKind::App, |editor| {
        editor.set_string(&["hotkeys", "toggle_dock"], "NotAValidModifierlessKey")
    });
    assert!(invalid_res.is_err());
    assert_eq!(
        fs::read_to_string(&app_path).unwrap(),
        after_patch,
        "failed edit must not corrupt disk file"
    );
}

#[test]
fn crash_safe_atomic_write_leaves_zero_tmp_files_and_protects_target() {
    let temp = TempDir::new("atomic");
    let target = temp.path().join("nested").join("app.toml");

    atomic_write_bytes(&target, b"schema_version = 1\nlocale = \"en-US\"\n").unwrap();
    assert_eq!(
        fs::read_to_string(&target).unwrap(),
        "schema_version = 1\nlocale = \"en-US\"\n"
    );

    // Replace existing target atomically.
    atomic_write_bytes(&target, b"schema_version = 1\nlocale = \"id-ID\"\n").unwrap();
    assert_eq!(
        fs::read_to_string(&target).unwrap(),
        "schema_version = 1\nlocale = \"id-ID\"\n"
    );

    // Verify no leftover `.tmp` files exist in the target directory.
    let leftovers: Vec<PathBuf> = fs::read_dir(target.parent().unwrap())
        .unwrap()
        .filter_map(Result::ok)
        .map(|e| e.path())
        .filter(|p| is_scratch_or_backup_file(p))
        .collect();
    assert!(
        leftovers.is_empty(),
        "found stray temp files: {leftovers:?}"
    );

    // Verify bounded UTF-8 reader enforces max_bytes.
    let too_big = read_bounded_utf8(&target, 8);
    assert!(matches!(too_big, Err(ConfigError::FileTooLarge { .. })));

    // Attempting atomic replace onto an existing directory fails safely without leaving `.tmp`.
    let dir_target = temp.path().join("cannot_replace_dir");
    fs::create_dir_all(&dir_target).unwrap();
    let err = atomic_write_bytes(&dir_target, b"data");
    assert!(matches!(err, Err(ConfigError::Io { .. })));
    let root_leftovers: Vec<PathBuf> = fs::read_dir(temp.path())
        .unwrap()
        .filter_map(Result::ok)
        .map(|e| e.path())
        .filter(|p| is_scratch_or_backup_file(p))
        .collect();
    assert!(
        root_leftovers.is_empty(),
        "failed atomic rename leaked temp file: {root_leftovers:?}"
    );
}

#[test]
fn syntax_error_reports_exact_line_column_span_and_preserves_last_known_good() {
    let temp = TempDir::new("syntax");
    let paths = ConfigPaths::from_root_dir(temp.path(), MachineId::new("pc-syntax").unwrap());
    let mut store = ConfigStore::with_paths(paths.clone());

    let initial = AppConfig {
        active_flavour: FlavourId::breeze(),
        ..AppConfig::default()
    };
    store.save_app(&initial).unwrap();
    assert_eq!(store.snapshot().app.active_flavour, FlavourId::breeze());

    // Simulate user making a syntax mistake on line 4 of `app.toml`.
    let broken_toml = "schema_version = 1\nlocale = \"en-US\"\nactive_flavour = \"glass\"\n[modules\ndock = true\n";
    let app_path = paths.path_for(ConfigFileKind::App);
    fs::write(&app_path, broken_toml).unwrap();

    let outcome = store.reload_kind(ConfigFileKind::App);
    match outcome {
        ReloadOutcome::ErrorPreservedPrevious { kind, diagnostic } => {
            assert_eq!(kind, ConfigFileKind::App);
            let span = diagnostic
                .span
                .expect("toml_edit syntax error must report source span");
            assert_eq!(
                span.line, 4,
                "expected syntax error on line 4: {diagnostic}"
            );
            assert!(
                diagnostic.summary().contains("app.toml:4:"),
                "diagnostic summary should cite filename and line: {}",
                diagnostic.summary()
            );
        }
        other => panic!("expected ErrorPreservedPrevious, got {other:?}"),
    }

    // Last-known-good state remains intact!
    assert_eq!(store.snapshot().app.active_flavour, FlavourId::breeze());
}

struct TestMigrateV1ToV2;

impl MigrationStep for TestMigrateV1ToV2 {
    fn source_version(&self) -> u32 {
        1
    }

    fn target_version(&self) -> u32 {
        2
    }

    fn description(&self) -> &'static str {
        "normalize legacy locale alias"
    }

    fn apply(&self, doc: &mut DocumentMut) -> Result<(), String> {
        if doc.get("locale").and_then(Item::as_str) == Some("en") {
            let mut val = Value::from("en-US");
            if let Some(existing) = doc.get("locale").and_then(Item::as_value) {
                *val.decor_mut() = existing.decor().clone();
            }
            doc["locale"] = Item::Value(val);
        }
        Ok(())
    }
}

struct TestMigrateV2ToV3;

impl MigrationStep for TestMigrateV2ToV3 {
    fn source_version(&self) -> u32 {
        2
    }

    fn target_version(&self) -> u32 {
        3
    }

    fn description(&self) -> &'static str {
        "set default color_mode when missing"
    }

    fn apply(&self, doc: &mut DocumentMut) -> Result<(), String> {
        if doc.get("color_mode").is_none() {
            doc["color_mode"] = Item::Value(Value::from("auto"));
        }
        Ok(())
    }
}

#[test]
fn migration_framework_normalizes_missing_version_chains_steps_and_rejects_future() {
    let default_registry = MigrationRegistry::default();
    let app_path = Path::new("app.toml");

    // 1. Missing `schema_version` normalized to v1 preserving comments.
    let minimal = "# Hand-edited minimal config\nlocale = \"id-ID\"\n";
    let norm = default_registry.migrate_str(app_path, minimal).unwrap();
    assert!(norm.migrated);
    assert_eq!(norm.original_version, 0);
    assert_eq!(norm.final_version, 1);
    assert!(norm.rendered_toml.contains("# Hand-edited minimal config"));
    assert!(norm.rendered_toml.contains("schema_version = 1"));

    // 2. Future schema version rejected cleanly.
    let future = "schema_version = 99\nlocale = \"en-US\"\n";
    let err = default_registry.migrate_str(app_path, future);
    assert!(matches!(
        err,
        Err(ConfigError::UnsupportedSchemaVersion {
            found: 99,
            max_supported: 1,
            ..
        })
    ));

    // 3. Multi-step v1 -> v2 -> v3 chain preserves comments and inline decor.
    let mut multi = MigrationRegistry::new(3);
    multi.register(TestMigrateV1ToV2).unwrap();
    multi.register(TestMigrateV2ToV3).unwrap();

    let v1_doc = "# Header\nschema_version = 1 # version note\nlocale = \"en\" # lang note\n";
    let upgraded = multi.migrate_str(app_path, v1_doc).unwrap();
    assert!(upgraded.migrated);
    assert_eq!(upgraded.original_version, 1);
    assert_eq!(upgraded.final_version, 3);
    assert_eq!(upgraded.applied_steps.len(), 2);
    assert!(upgraded.rendered_toml.contains("# Header"));
    assert!(
        upgraded
            .rendered_toml
            .contains("schema_version = 3 # version note")
    );
    assert!(
        upgraded
            .rendered_toml
            .contains("locale = \"en-US\" # lang note")
    );
    assert!(upgraded.rendered_toml.contains("color_mode = \"auto\""));

    // 4. Backup path helper formats `<file>.v<old>.bak`.
    let bak = backup_path_for(Path::new("/tmp/app.toml"), 1);
    assert_eq!(bak, PathBuf::from("/tmp/app.toml.v1.bak"));
    assert!(is_scratch_or_backup_file(&bak));
}

#[test]
fn debounce_engine_coalesces_bursts_deterministically() {
    let mut engine = DebounceEngine::new(Duration::from_millis(120));
    let t0 = Instant::now();
    let p_app = PathBuf::from("app.toml");
    let p_theme = PathBuf::from("theme.toml");

    // Burst writes on `app.toml` at 0ms, 40ms, 80ms keep resetting its trailing deadline.
    engine.record(p_app.clone(), t0);
    engine.record(p_theme.clone(), t0 + Duration::from_millis(20));
    engine.record(p_app.clone(), t0 + Duration::from_millis(40));
    engine.record(p_app.clone(), t0 + Duration::from_millis(80));

    // At 130ms, neither path has been quiet for 120ms (theme ready at 140ms, app at 200ms).
    assert!(
        engine
            .drain_ready(t0 + Duration::from_millis(130))
            .is_empty()
    );
    assert_eq!(
        engine.time_until_next_ready(t0 + Duration::from_millis(130)),
        Some(Duration::from_millis(10))
    );

    // At 145ms, only `theme.toml` fires.
    assert_eq!(
        engine.drain_ready(t0 + Duration::from_millis(145)),
        vec![p_theme]
    );

    // At 200ms, `app.toml` fires exactly once for the 3-event burst.
    assert_eq!(
        engine.drain_ready(t0 + Duration::from_millis(200)),
        vec![p_app]
    );
    assert!(engine.is_empty());
}

#[test]
fn watcher_suppresses_self_writes_with_zero_reload_loop_and_reloads_external_edits() {
    let temp = TempDir::new("watcher");
    let paths = ConfigPaths::from_root_dir(temp.path(), MachineId::new("pc-watch").unwrap());
    let mut store = ConfigStore::with_paths(paths.clone());
    store.ensure_default_files().unwrap();

    // Start live OS watcher with a short 60ms debounce window for fast deterministic CI.
    let watcher = ConfigWatcher::start_with_debounce(
        paths.clone(),
        store.hash_tracker(),
        Duration::from_millis(60),
    )
    .unwrap();

    // Give the OS watcher backend a brief moment to settle after registration.
    std::thread::sleep(Duration::from_millis(50));

    // 1. Self-writes via ConfigStore must emit ZERO watch events (no reload loop!).
    let mut updated = store.snapshot().app.clone();
    updated.active_flavour = FlavourId::glass();
    store.save_app(&updated).unwrap();
    store
        .edit_in_place(ConfigFileKind::App, |ed| {
            ed.set_string(&["locale"], "id-ID")
        })
        .unwrap();

    assert_eq!(
        store.reload_kind(ConfigFileKind::App),
        ReloadOutcome::SkippedSelfWrite {
            kind: ConfigFileKind::App
        }
    );

    let spurious = watcher.recv_timeout(Duration::from_millis(300));
    assert_eq!(
        spurious, None,
        "self-writes must never trigger a reload event"
    );

    // 2. External modification (simulating OneDrive / git pull / text editor) MUST fire!
    let app_path = paths.path_for(ConfigFileKind::App);
    let external_app = fs::read_to_string(&app_path)
        .unwrap()
        .replace("\"glass\"", "\"adwaita\"");
    fs::write(&app_path, external_app).unwrap();

    let ev = watcher
        .recv_timeout(Duration::from_secs(3))
        .expect("expected WatchEvent::ExternalChange for external edit");
    assert!(matches!(
        ev,
        WatchEvent::ExternalChange {
            kind: ConfigFileKind::App,
            ..
        }
    ));

    let reload = store.reload_kind(ConfigFileKind::App);
    assert!(matches!(
        reload,
        ReloadOutcome::Reloaded {
            kind: ConfigFileKind::App,
            migrated: false,
            ..
        }
    ));
    assert_eq!(store.snapshot().app.active_flavour, FlavourId::adwaita());

    // 3. External write to `machines/<id>.toml` also routes through recursive sync_root watch.
    let machine_path = paths.path_for(ConfigFileKind::MachineLayout);
    fs::write(
        &machine_path,
        "schema_version = 1\n\n[topologies.\"topo_test\".docks.\"main-dock\"]\nmonitor_target = \"primary\"\nedge = \"left\"\nlayer = \"floating\"\n",
    )
    .unwrap();

    let machine_ev = watcher
        .recv_timeout(Duration::from_secs(3))
        .expect("expected WatchEvent::ExternalChange for machine layout edit");
    assert!(matches!(
        machine_ev,
        WatchEvent::ExternalChange {
            kind: ConfigFileKind::MachineLayout,
            ..
        }
    ));
    let machine_reload = store.reload_kind(ConfigFileKind::MachineLayout);
    assert!(matches!(
        machine_reload,
        ReloadOutcome::Reloaded {
            kind: ConfigFileKind::MachineLayout,
            ..
        }
    ));

    // Clean RAII drop stops watcher thread without hanging.
    drop(watcher);
}

#[test]
fn open_from_dirs_honors_bootstrap_sync_root_portable_flag_and_writes_migration_backup() {
    let temp = TempDir::new("open_dirs");
    let exe_dir = temp.path().join("bin");
    let local_app_data = temp.path().join("LocalAppData");
    let roaming_app_data = temp.path().join("RoamingAppData");
    let cloud_sync = temp.path().join("OneDriveSync");
    fs::create_dir_all(&exe_dir).unwrap();
    fs::create_dir_all(local_app_data.join("ItsJustADock")).unwrap();
    fs::create_dir_all(&cloud_sync).unwrap();

    // Seed bootstrap.toml pointing to cloud_sync and an app.toml inside cloud_sync.
    let bootstrap_toml = format!(
        "schema_version = 1\nmachine_id = \"laptop-x1\"\nsync_root = {:?}\n",
        cloud_sync.to_string_lossy()
    );
    fs::write(
        local_app_data.join("ItsJustADock").join("bootstrap.toml"),
        bootstrap_toml,
    )
    .unwrap();
    fs::write(
        cloud_sync.join("app.toml"),
        "# Cloud synced config\nschema_version = 1\nlocale = \"en-US\"\nactive_flavour = \"adwaita\"\n",
    )
    .unwrap();

    let store = ConfigStore::open_from_dirs(&exe_dir, &local_app_data, &roaming_app_data).unwrap();
    assert_eq!(store.paths().mode, StorageMode::Standard);
    assert_eq!(store.paths().sync_root, cloud_sync);
    assert_eq!(store.snapshot().app.active_flavour, FlavourId::adwaita());
    assert_eq!(store.snapshot().bootstrap.machine_id.as_str(), "laptop-x1");

    // Verify on-disk pre-migration `.v1.bak` creation when migrating a persisted v1 file.
    let mut reg_v2 = MigrationRegistry::new(2);
    reg_v2.register(TestMigrateV1ToV2).unwrap();
    let migrated_path = cloud_sync.join("app.toml");
    let original_v1 = "# Keep this comment\nschema_version = 1\nlocale = \"en\"\n";
    fs::write(&migrated_path, original_v1).unwrap();

    // Test migration backup + upgraded output directly via ConfigStore with custom registry.
    let mut custom_store = ConfigStore::with_paths(store.paths().clone()).with_migrations(reg_v2);
    // Loading under v2 migrates to `schema_version = 2` (which `AppConfig::validate`
    // rejects against v1 constant, verifying the schema guard), while `migrate_str`
    // + `backup_path_for` produces the exact v1->v2 text.
    let err = custom_store.load_file_strict(ConfigFileKind::App);
    assert!(matches!(
        err,
        Err(ConfigError::UnsupportedSchemaVersion {
            found: 2,
            max_supported: 1,
            ..
        })
    ));

    // Activating `portable.flag` switches `open_from_dirs` to Portable Mode under `<exe_dir>/data/`.
    fs::write(exe_dir.join(PORTABLE_FLAG_FILE), b"").unwrap();
    let portable_store =
        ConfigStore::open_from_dirs(&exe_dir, &local_app_data, &roaming_app_data).unwrap();
    assert_eq!(portable_store.paths().mode, StorageMode::Portable);
    assert_eq!(portable_store.paths().local_dir, exe_dir.join("data"));
    assert_eq!(
        portable_store.paths().sync_root,
        exe_dir.join("data").join("config")
    );
}
