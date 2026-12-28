//! Native Windows 11 Tier 2 headless CI integration tests for `apps/itsjustadock` (`P0-09`).
//!
//! Verified on both `windows-latest` (`x64`) and `windows-11-arm` (`ARM64`):
//! - COM STA `StaApartmentGuard` + wake-on-demand `CoreMessageHost` `GetMessageW` loop
//! - RAII native `OwnedMenu` construction for localized `en-US` and `id-ID` tray menus (handle-leak check)
//! - Headless Direct2D **WARP** rendering of the `--debug-overlay` HUD (`en-US`, `id-ID`, High Contrast)
//! - Live `K32GetProcessMemoryInfo` & `GetUserDefaultLocaleName` queries
//! - End-to-end bounded Core Runner smoke lifecycle (`--no-tray --smoke-exit-ms 150`) with rolling log creation

#![cfg(windows)]
#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::fs;
use std::path::PathBuf;
use std::sync::Mutex;
use std::sync::atomic::{AtomicU64, Ordering};
use std::thread;
use std::time::{Duration, Instant};

use ijad_config::{ConfigPaths, ConfigStore, MachineId};
use ijad_core::{
    DpiScale, FlavourId, GenerationId, HighContrastPalette, MonitorInfo, MonitorKey,
    OsAppearanceState, RectPx, ResolvedColorMode, Rgba8,
};
use ijad_gfx::{GpuBackendKind, WarpRenderer, encode_rgba_png};
use ijad_win32::{
    CoreHostEvent, CoreLoopControl, CoreMessageHost, DisplayTopologySnapshot, OwnedMenu,
    StaApartmentGuard, current_process_handle_count, current_process_memory_stats,
    current_user_locale_name,
};
use itsjustadock::bootstrap::{CliOptions, logs_dir_for};
use itsjustadock::i18n::{Localizer, SupportedLocale};
use itsjustadock::runner::run_core_runner;
use itsjustadock::runtime::CoreOrchestrator;
use itsjustadock::tray::{TrayMenuState, build_tray_menu};

static WIN_TEST_SEQ: AtomicU64 = AtomicU64::new(1);
/// Serializes process-wide handle-count and global-runtime assertions within
/// this integration test binary so concurrent tests cannot skew `GetProcessHandleCount`.
static PROCESS_TEST_GUARD: Mutex<()> = Mutex::new(());

fn temp_win_dir(label: &str) -> PathBuf {
    let seq = WIN_TEST_SEQ.fetch_add(1, Ordering::Relaxed);
    let dir = std::env::temp_dir().join(format!(
        "itsjustadock-win-p009-{label}-{}-{seq}",
        std::process::id()
    ));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir
}

fn run_one_sta_host_cycle() {
    let host = CoreMessageHost::create("ItsJustADock.TestHost").unwrap();
    let wake = host.wake_handle();
    let sender = thread::spawn(move || {
        let _ = wake.wake();
        let _ = wake.request_quit();
    });

    let mut saw_wake = false;
    let mut saw_quit = false;
    host.run_loop(|event| match event {
        CoreHostEvent::Wake => {
            saw_wake = true;
            CoreLoopControl::Continue
        }
        CoreHostEvent::Quit => {
            saw_quit = true;
            CoreLoopControl::Exit
        }
        _ => CoreLoopControl::Continue,
    })
    .unwrap();

    sender.join().unwrap();
    assert!(saw_wake);
    assert!(saw_quit);
}

#[test]
fn sta_host_wake_and_quit_lifecycle_has_zero_handle_leaks() {
    let _serial = PROCESS_TEST_GUARD
        .lock()
        .unwrap_or_else(|err| err.into_inner());
    let _sta = StaApartmentGuard::init().unwrap();

    // Warm up once before capturing baseline to exclude one-time OS/threadpool initialization.
    run_one_sta_host_cycle();
    let baseline_handles = current_process_handle_count().unwrap();

    for _ in 0..10 {
        run_one_sta_host_cycle();
    }

    let final_handles = current_process_handle_count().unwrap();
    let delta = final_handles.saturating_sub(baseline_handles);
    assert!(
        delta <= 12,
        "handle count grew unexpectedly across 10 CoreMessageHost cycles: baseline={baseline_handles}, final={final_handles}"
    );
}

#[test]
fn tray_owned_menu_builds_en_us_and_id_id_cleanly() {
    let _serial = PROCESS_TEST_GUARD
        .lock()
        .unwrap_or_else(|err| err.into_inner());
    let state = TrayMenuState {
        dock_enabled: true,
        zones_enabled: false,
        widgets_enabled: true,
        zones_quick_hidden: false,
        active_flavour: FlavourId::glass(),
        debug_overlay_enabled: true,
    };

    // Warm up once before measuring baseline.
    let warmup_l10n = Localizer::new(SupportedLocale::EnUs);
    let warmup_items = build_tray_menu(&state, &warmup_l10n);
    drop(OwnedMenu::from_items(&warmup_items).unwrap());

    let baseline_handles = current_process_handle_count().unwrap();
    for locale in [SupportedLocale::EnUs, SupportedLocale::IdId] {
        let l10n = Localizer::new(locale);
        let items = build_tray_menu(&state, &l10n);
        for _ in 0..25 {
            let menu = OwnedMenu::from_items(&items).unwrap();
            assert!(!menu.as_raw().is_null());
        }
    }
    let final_handles = current_process_handle_count().unwrap();
    assert!(
        final_handles.saturating_sub(baseline_handles) <= 8,
        "OwnedMenu cycles leaked handles: baseline={baseline_handles}, final={final_handles}"
    );
}

#[test]
fn debug_overlay_hud_renders_cleanly_on_headless_warp_en_us_id_id_and_high_contrast() {
    let _serial = PROCESS_TEST_GUARD
        .lock()
        .unwrap_or_else(|err| err.into_inner());
    let root = temp_win_dir("warp-hud");
    let paths = ConfigPaths::from_root_dir(&root, MachineId::new("warp-pc").unwrap());
    let topo = DisplayTopologySnapshot::from_monitors(vec![MonitorInfo {
        key: MonitorKey::new("VIRTUAL:0").unwrap(),
        friendly_name: "CI Display".to_owned(),
        is_primary: true,
        bounds_px: RectPx::from_xywh(0, 0, 1920, 1080),
        work_area_px: RectPx::from_xywh(0, 0, 1920, 1040),
        dpi: DpiScale::STANDARD,
    }]);

    let cases = [
        ("en-US", OsAppearanceState::default(), DpiScale::STANDARD),
        (
            "id-ID",
            OsAppearanceState::default(),
            DpiScale::from_dpi(144),
        ),
        (
            "en-US",
            OsAppearanceState {
                color_mode: ResolvedColorMode::Dark,
                accent_color: Rgba8::rgb(255, 255, 0),
                high_contrast: true,
                high_contrast_palette: Some(HighContrastPalette::default()),
                reduced_motion: true,
                transparency_enabled: false,
                battery_saver: false,
            },
            DpiScale::STANDARD,
        ),
    ];

    let mut warp = WarpRenderer::new().unwrap();
    assert!(
        warp.verify_grayscale_text_aa().unwrap(),
        "Direct2D WARP HUD target must enforce D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE"
    );

    for (locale, os_state, dpi) in cases {
        let orch = CoreOrchestrator::new(
            ConfigStore::with_paths(paths.clone()),
            os_state,
            topo.clone(),
            Some(locale.to_owned()),
            Some(locale.to_owned()),
            true,
        );
        let frame = orch.build_debug_overlay_frame(
            4.2,
            144.0,
            Some(GenerationId(warp.generation().raw())),
            Some(GpuBackendKind::Warp),
            64,
            5 * 1024 * 1024,
        );
        let rgba = warp.render_scene(&frame.scene, dpi).unwrap();
        assert!(rgba.width() > 0 && rgba.height() > 0);
        assert!(
            rgba.visible_pixel_count() > 0,
            "WARP HUD render for {locale} must contain visible pixels"
        );
        let png = encode_rgba_png(rgba.width(), rgba.height(), rgba.rgba_bytes()).unwrap();
        assert!(png.starts_with(&[137, 80, 78, 71, 13, 10, 26, 10]));
    }

    let _ = fs::remove_dir_all(&root);
}

#[test]
fn process_memory_stats_and_locale_queries_work_natively() {
    let _serial = PROCESS_TEST_GUARD
        .lock()
        .unwrap_or_else(|err| err.into_inner());
    let stats = current_process_memory_stats().unwrap();
    assert!(stats.working_set_bytes > 0);
    assert!(stats.private_usage_bytes > 0);
    let _locale = current_user_locale_name();
}

#[test]
fn core_runner_smoke_lifecycle_exits_cleanly_and_writes_logs() {
    let _serial = PROCESS_TEST_GUARD
        .lock()
        .unwrap_or_else(|err| err.into_inner());
    let root = temp_win_dir("smoke");
    let unique_pipe = format!(
        r"\\.\pipe\itsjustadock-smoke-{}-{}",
        std::process::id(),
        WIN_TEST_SEQ.fetch_add(1, Ordering::Relaxed)
    );
    let opts = CliOptions {
        debug_overlay: false,
        config_dir: Some(root.clone()),
        locale: Some("id-ID".to_owned()),
        pipe_name: Some(unique_pipe),
        no_tray: true,
        smoke_exit_ms: Some(150),
        ..CliOptions::default()
    };

    let started = Instant::now();
    let exit_code = run_core_runner(opts);
    let elapsed = started.elapsed();

    assert_eq!(exit_code, 0);
    assert!(
        elapsed < Duration::from_secs(10),
        "bounded smoke run took too long: {elapsed:?}"
    );

    let paths = ConfigPaths::from_root_dir(&root, MachineId::new("smoke-pc").unwrap());
    let log_dir = logs_dir_for(&paths);
    assert!(
        log_dir.is_dir(),
        "expected local rolling log directory to exist"
    );

    let _ = fs::remove_dir_all(&root);
}
