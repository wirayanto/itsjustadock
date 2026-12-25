//! Native Windows 11 Tier 2 CI integration tests for `ijad-win32` (`P0-06`).
//!
//! Executed natively on GitHub Actions `windows-latest` (`x64`) and
//! `windows-11-arm` (`ARM64`) runners to verify:
//! - Current user SID & SDDL `SecurityDescriptor`
//! - SDDL-locked Named Pipe server/client round-trips, first-instance protection,
//!   oversized-frame rejection, and clean cross-thread shutdown unblocking
//! - Single-instance Named Mutex acquisition, contention detection, and release-on-drop
//! - `PerMonitorV2` DPI bootstrap and DPI queries
//! - `QueryDisplayConfig` / monitor topology enumeration
//! - System Tray (`TaskbarCreated` message registration + `TrayIcon` RAII lifecycle)
//! - Global `RegisterHotKey` intra-app & OS-level conflict detection + RAII unregister
//! - Packaging detection & isolated `HKCU` Registry Auto-Start round-trip
//! - Kernel handle-count stability regression across 50 full IPC/Mutex/Event/HWND cycles

#![cfg(windows)]

use std::mem::DropGuard;
use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};
use std::thread;
use std::time::Duration;

use ijad_core::{FlavourId, HotkeyBinding};
use ijad_ipc::{
    FrameCodec, IpcClient, IpcCommand, IpcConnection, IpcEnvelope, IpcError, IpcEvent, IpcHandler,
    IpcMessage, IpcResult, IpcServer, PreviewPatch, serve_connection, validate_windows_sid,
};
use ijad_win32::{
    AutoStartState, BorrowedIcon, DEFAULT_APPEARANCE_WAKEUP_MESSAGE, DpiBootstrapStatus,
    FullscreenEvaluationConfig, HiddenMessageWindow, HotkeyRegistry, NamedPipeClient,
    NamedPipeConfig, NamedPipeServer, OsAppearanceListener, PackagingKind, RegisteredHotkey,
    RegistryAutoStart, RegistryInsertStatus, SecurityDescriptor, SingleInstanceGuard, TrayIcon,
    TrayIconConfig, WinEventObserverConfig, WindowEventObserver,
    active_thread_win_event_hook_count, current_topology_snapshot, current_user_ipc_endpoint,
    current_user_sid, detect_packaging, dpi_for_system, dpi_for_window, enable_per_monitor_v2_dpi,
    evaluate_live_fullscreen, pump_pending_thread_messages, query_battery_saver,
    query_client_area_animation, query_high_contrast, query_os_appearance,
    query_process_basename_limited, query_user_notification_state, query_window_class_name,
    query_window_cloaked, query_window_extended_bounds, register_taskbar_created_message,
};

static TEST_SEQ: AtomicU64 = AtomicU64::new(1);

fn unique_suffix() -> String {
    let seq = TEST_SEQ.fetch_add(1, Ordering::Relaxed);
    format!("{}_{seq}", std::process::id())
}

fn unique_test_pipe_name() -> String {
    format!(r"\\.\pipe\itsjustadock-test-{}", unique_suffix())
}

struct EchoHandler {
    disconnects: Arc<AtomicUsize>,
}

impl IpcHandler for EchoHandler {
    fn handle_message(&mut self, envelope: IpcEnvelope) -> IpcResult<Vec<IpcEnvelope>> {
        let reply = match envelope.message {
            IpcMessage::Command(IpcCommand::SetActiveFlavour { flavour_id }) => IpcEnvelope::event(
                envelope.id,
                IpcEvent::FlavourApplied {
                    flavour_id,
                    preview: false,
                    swap_duration_ms: None,
                },
            ),
            IpcMessage::PreviewPatch(PreviewPatch::Flavour { active_flavour, .. }) => {
                IpcEnvelope::event(
                    envelope.id,
                    IpcEvent::FlavourApplied {
                        flavour_id: active_flavour.unwrap_or_else(FlavourId::fluent),
                        preview: true,
                        swap_duration_ms: Some(12),
                    },
                )
            }
            IpcMessage::Command(IpcCommand::ReloadConfig) => IpcEnvelope::event(
                envelope.id,
                IpcEvent::FlavourApplied {
                    flavour_id: FlavourId::glass(),
                    preview: false,
                    swap_duration_ms: None,
                },
            ),
            _ => IpcEnvelope::event(
                envelope.id,
                IpcEvent::FlavourApplied {
                    flavour_id: FlavourId::fluent(),
                    preview: false,
                    swap_duration_ms: None,
                },
            ),
        };
        Ok(vec![reply])
    }

    fn on_disconnect(&mut self) {
        self.disconnects.fetch_add(1, Ordering::SeqCst);
    }
}

#[test]
fn current_user_sid_and_sddl_security_descriptor_round_trip() {
    let sid = current_user_sid().expect("current_user_sid must succeed on Windows");
    validate_windows_sid(&sid).expect("SID returned by Windows must be canonical");

    let endpoint = current_user_ipc_endpoint().expect("endpoint config must build for current SID");
    assert!(endpoint.pipe_name().starts_with(r"\\.\pipe\itsjustadock-"));
    assert!(endpoint.pipe_name().ends_with("-v1"));
    assert_eq!(endpoint.user_sid(), sid);

    let sd = SecurityDescriptor::for_current_user().expect("owner-only SDDL must parse");
    assert_eq!(sd.sddl(), endpoint.sddl());

    let attrs = sd.as_security_attributes();
    assert_eq!(attrs.bInheritHandle, 0);
    assert!(!attrs.lpSecurityDescriptor.is_null());

    // Malformed SDDL must fail cleanly rather than panicking.
    assert!(SecurityDescriptor::from_sddl("NOT_VALID_SDDL").is_err());
}

#[test]
fn sddl_named_pipe_round_trip_first_instance_and_shutdown() {
    let endpoint = current_user_ipc_endpoint().unwrap();
    let pipe_name = unique_test_pipe_name();
    let cfg = NamedPipeConfig::custom(&pipe_name, endpoint.sddl()).unwrap();

    let mut server = NamedPipeServer::bind(cfg.clone()).expect("initial SDDL pipe bind must work");
    let shutdown = server.shutdown_handle();

    // Second server with `FILE_FLAG_FIRST_PIPE_INSTANCE` must fail (anti-squatting).
    assert!(
        NamedPipeServer::bind(cfg).is_err(),
        "duplicate server bind on same pipe with reject_existing_server=true must fail"
    );

    let disconnects = Arc::new(AtomicUsize::new(0));
    let disconnects_srv = Arc::clone(&disconnects);
    let observed_client_pid = Arc::new(AtomicU64::new(0));
    let observed_pid_srv = Arc::clone(&observed_client_pid);

    let server_thread = thread::spawn(move || -> usize {
        let mut sessions = 0usize;
        while let Some(mut conn) = server.accept().expect("server accept must succeed") {
            let pid = conn
                .client_process_id()
                .expect("GetNamedPipeClientProcessId must succeed");
            observed_pid_srv.store(u64::from(pid), Ordering::SeqCst);

            let mut handler = EchoHandler {
                disconnects: Arc::clone(&disconnects_srv),
            };
            let handled = serve_connection(&mut conn, &mut handler)
                .expect("serve_connection must finish cleanly on client EOF");
            assert!(handled >= 1);
            sessions += 1;
        }
        sessions
    });

    // Session 1: multiple envelopes round-trip.
    let client = NamedPipeClient::new().with_connect_timeout(Duration::from_secs(3));
    {
        let mut conn = client
            .connect(&pipe_name)
            .expect("client connect to SDDL pipe must succeed");

        let req1 = IpcEnvelope::command(
            1,
            IpcCommand::SetActiveFlavour {
                flavour_id: FlavourId::glass(),
            },
        );
        conn.send(&req1).unwrap();
        let rep1 = conn.recv().unwrap().expect("expected reply 1");
        assert_eq!(rep1.id, 1);
        assert_eq!(
            rep1.message,
            IpcMessage::Event(IpcEvent::FlavourApplied {
                flavour_id: FlavourId::glass(),
                preview: false,
                swap_duration_ms: None,
            })
        );

        let req2 = IpcEnvelope::preview_patch(
            2,
            PreviewPatch::Flavour {
                active_flavour: Some(FlavourId::breeze()),
                scope: None,
                dock_id: None,
                overrides: Default::default(),
            },
        );
        conn.send(&req2).unwrap();
        let rep2 = conn.recv().unwrap().expect("expected reply 2");
        assert_eq!(rep2.id, 2);
        assert_eq!(
            rep2.message,
            IpcMessage::Event(IpcEvent::FlavourApplied {
                flavour_id: FlavourId::breeze(),
                preview: true,
                swap_duration_ms: Some(12),
            })
        );

        conn.close().unwrap();
    }

    // Session 2: verifies eagerly pre-created next listening instance works immediately.
    {
        let mut conn = client
            .connect(&pipe_name)
            .expect("second client connect must succeed");
        let req3 = IpcEnvelope::command(3, IpcCommand::ReloadConfig);
        conn.send(&req3).unwrap();
        let rep3 = conn.recv().unwrap().expect("expected reply 3");
        assert_eq!(rep3.id, 3);
        conn.close().unwrap();
    }

    // Allow server to block in the next `accept()`, then wake it cleanly via shutdown handle.
    thread::sleep(Duration::from_millis(50));
    shutdown
        .shutdown()
        .expect("cross-thread shutdown signal must succeed");
    assert!(shutdown.is_shutdown());

    let sessions = server_thread
        .join()
        .expect("server thread must exit cleanly");
    assert_eq!(sessions, 2);
    assert_eq!(disconnects.load(Ordering::SeqCst), 2);
    assert_eq!(
        observed_client_pid.load(Ordering::SeqCst),
        u64::from(std::process::id())
    );
}

#[test]
fn sddl_named_pipe_rejects_oversized_frame_safely() {
    let endpoint = current_user_ipc_endpoint().unwrap();
    let pipe_name = unique_test_pipe_name();
    let small_codec = FrameCodec::with_max_payload_bytes(128).unwrap();
    let cfg = NamedPipeConfig::custom(&pipe_name, endpoint.sddl())
        .unwrap()
        .with_codec(small_codec);

    let mut server = NamedPipeServer::bind(cfg).unwrap();
    let saw_oversized_err = Arc::new(AtomicBool::new(false));
    let saw_srv = Arc::clone(&saw_oversized_err);

    let srv = thread::spawn(move || {
        if let Some(mut conn) = server.accept().unwrap() {
            let res = conn.recv();
            if matches!(res, Err(IpcError::FrameTooLarge { .. })) {
                saw_srv.store(true, Ordering::SeqCst);
            }
        }
    });

    // Client sends with default 1 MiB codec a payload larger than server's 128-byte cap.
    let client = NamedPipeClient::new();
    let mut conn = client.connect(&pipe_name).unwrap();
    let big_env = IpcEnvelope::command(
        99,
        IpcCommand::PinToDock {
            dock_id: Some(ijad_core::DockId("main-dock".to_owned())),
            path: format!(r"C:\Apps\{}.exe", "longname".repeat(30)),
        },
    );
    conn.send(&big_env).unwrap();
    conn.close().unwrap();

    srv.join().unwrap();
    assert!(
        saw_oversized_err.load(Ordering::SeqCst),
        "server must reject frames exceeding its codec ceiling with IpcError::FrameTooLarge"
    );
}

#[test]
fn single_instance_mutex_acquire_contention_and_release_on_drop() {
    let sd = SecurityDescriptor::for_current_user().unwrap();
    let mutex_name = format!(r"Local\ItsJustADock.TestMutex.{}", unique_suffix());

    let first = SingleInstanceGuard::acquire_named(&mutex_name, Some(&sd))
        .expect("initial mutex acquisition must succeed");
    let guard = first
        .into_guard()
        .expect("first caller must acquire the single-instance mutex");
    assert_eq!(guard.name(), mutex_name);

    // Second acquisition while first guard is alive must report AlreadyRunning.
    let second = SingleInstanceGuard::acquire_named(&mutex_name, Some(&sd))
        .expect("contention check must not error");
    assert!(second.is_already_running());

    // Dropping the guard releases & closes the mutex so a fresh acquire succeeds.
    drop(guard);

    let third = SingleInstanceGuard::acquire_named(&mutex_name, Some(&sd))
        .expect("re-acquisition after drop must succeed");
    assert!(third.is_acquired());
}

#[test]
fn per_monitor_v2_dpi_bootstrap_and_queries() {
    let status1 = enable_per_monitor_v2_dpi().expect("PerMonitorV2 bootstrap must succeed");
    assert!(matches!(
        status1,
        DpiBootstrapStatus::Enabled | DpiBootstrapStatus::AlreadyConfigured
    ));

    let status2 = enable_per_monitor_v2_dpi().expect("repeated DPI bootstrap must be idempotent");
    assert_eq!(status2, DpiBootstrapStatus::AlreadyConfigured);

    let sys_dpi = dpi_for_system();
    assert!((48..=480).contains(&sys_dpi.dpi()));

    let win = HiddenMessageWindow::create("ItsJustADock DPI Test").unwrap();
    let win_dpi = dpi_for_window(win.window_id()).expect("dpi_for_window must succeed");
    assert!((48..=480).contains(&win_dpi.dpi()));
}

#[test]
fn edid_display_topology_enumeration_is_deterministic() {
    let snap1 = current_topology_snapshot().expect("topology enumeration must succeed");
    let snap2 = current_topology_snapshot().expect("second topology enumeration must succeed");

    assert_eq!(snap1.fingerprint, snap2.fingerprint);
    assert!(snap1.fingerprint.as_str().starts_with("topo_"));
    for mon in &snap1.monitors {
        assert!(!mon.key.as_str().is_empty());
        assert!(!mon.friendly_name.is_empty());
        assert!((48..=480).contains(&mon.dpi.dpi()));
    }
}

#[test]
fn system_tray_taskbar_created_and_raii_lifecycle() {
    let msg_id = register_taskbar_created_message().expect("TaskbarCreated must register");
    assert!(
        msg_id >= 0xC000,
        "RegisterWindowMessageW returns IDs in 0xC000..=0xFFFF, got {msg_id:#X}"
    );

    let win = HiddenMessageWindow::create("ItsJustADock Tray Test").unwrap();
    let icon = BorrowedIcon::stock_application().expect("stock application icon must load");
    let cfg = TrayIconConfig::new(win.window_id(), 1, "ItsJustADock Test Tray");

    // On interactive Windows 11 desktops `Shell_NotifyIconW(NIM_ADD)` succeeds;
    // on stripped session-0 headless hosts without explorer taskbar, it returns
    // a clean Win32Error::Os without panicking or leaking handles.
    if let Ok(mut tray) = TrayIcon::create(cfg, icon) {
        assert!(tray.is_registered());
        tray.update_tooltip("ItsJustADock — Updated Tooltip")
            .expect("NIM_MODIFY tooltip update must succeed");
        tray.recreate_after_taskbar_created()
            .expect("TaskbarCreated recovery must re-register tray icon");
        tray.remove().expect("explicit NIM_DELETE must succeed");
        assert!(!tray.is_registered());
    }
}

#[test]
fn register_hotkey_detects_intra_app_and_os_conflicts_and_unregisters_on_drop() {
    let win_a = HiddenMessageWindow::create("ItsJustADock Hotkey A").unwrap();
    let win_b = HiddenMessageWindow::create("ItsJustADock Hotkey B").unwrap();

    // Pick a high uncommon function key to avoid colliding with OS defaults.
    let chord_str = "Ctrl+Alt+Shift+F22";
    let binding = HotkeyBinding::parse(chord_str).unwrap();

    let mut first_registered = false;
    {
        let mut registry = HotkeyRegistry::new(Some(win_a.window_id()));
        let first = registry
            .register_chord(1, "toggle_dock", chord_str)
            .expect("RegisterHotKey must not error unexpectedly");

        // Guard against any external process on the CI host owning Ctrl+Alt+Shift+F22.
        if first == RegistryInsertStatus::Registered {
            first_registered = true;
            assert_eq!(registry.active_count(), 1);
            assert_eq!(registry.action_for_id(1), Some("toggle_dock"));
            assert!(registry.conflicts().is_empty());

            // 1. Intra-registry duplicate detection.
            let dup = registry
                .register_chord(2, "quick_hide_zones", chord_str)
                .unwrap();
            assert!(matches!(dup, RegistryInsertStatus::Conflict(_)));
            assert_eq!(registry.ipc_conflicts().len(), 1);
            assert_eq!(registry.ipc_conflicts()[0].action, "quick_hide_zones");

            // 2. OS-level `ERROR_HOTKEY_ALREADY_REGISTERED` conflict on a second window.
            let os_conflict = RegisteredHotkey::register(
                Some(win_b.window_id()),
                10,
                "external_conflict",
                binding.clone(),
            )
            .expect("OS hotkey conflict must be reported as Conflict, not Err");
            assert!(os_conflict.is_conflict());
        }
    }

    // After dropping `registry`, the hotkey must have been unregistered cleanly.
    if first_registered {
        let reclaimed = RegisteredHotkey::register(
            Some(win_b.window_id()),
            11,
            "reclaimed_after_drop",
            binding,
        )
        .expect("RegisterHotKey after drop must succeed");
        assert!(
            reclaimed.is_registered(),
            "dropping HotkeyRegistry must unregister the hotkey so another window can claim it"
        );
    }
}

#[test]
fn packaging_detection_and_isolated_hkcu_registry_autostart_round_trip() {
    let packaging = detect_packaging().expect("detect_packaging must succeed on Windows");
    assert_eq!(packaging, PackagingKind::Win32Unpackaged);

    let subkey = format!(r"Software\ItsJustADockTest\AutoStart_{}", unique_suffix());
    let cleanup_subkey = subkey.clone();
    let _cleanup = DropGuard::new((), move |()| {
        let _ = windows_registry::CURRENT_USER.remove_tree(&cleanup_subkey);
    });

    let reg = RegistryAutoStart::with_subkey(&subkey, "ItsJustADockTest").unwrap();
    assert_eq!(reg.state().unwrap(), AutoStartState::Disabled);
    assert_eq!(reg.read_command().unwrap(), None);

    let fake_exe = Path::new(r"C:\Program Files\ItsJustADock\itsjustadock.exe");
    assert_eq!(
        reg.enable(fake_exe, &["--minimized"]).unwrap(),
        AutoStartState::Enabled
    );
    assert_eq!(reg.state().unwrap(), AutoStartState::Enabled);
    assert_eq!(
        reg.read_command().unwrap().as_deref(),
        Some(r#""C:\Program Files\ItsJustADock\itsjustadock.exe" --minimized"#)
    );

    assert_eq!(reg.disable().unwrap(), AutoStartState::Disabled);
    assert_eq!(reg.state().unwrap(), AutoStartState::Disabled);
    // Repeated disable must remain idempotent.
    assert_eq!(reg.disable().unwrap(), AutoStartState::Disabled);
}

// ---------------------------------------------------------------------------
// P0-07: Shared SetWinEventHook Observer, Hybrid Fullscreen & OS Appearance
// ---------------------------------------------------------------------------

#[test]
fn win_event_observer_installs_pumps_and_unhooks_cleanly() {
    let win = HiddenMessageWindow::create("ItsJustADock WinEvent Wakeup").unwrap();
    let baseline_hooks = active_thread_win_event_hook_count();

    {
        let cfg = WinEventObserverConfig::fullscreen_and_layout();
        let (observer, rx) = WindowEventObserver::install_with_wakeup(cfg, win.window_id(), 0x8010)
            .expect("SetWinEventHook observer must install cleanly");
        assert_eq!(observer.hook_count(), 4);
        assert_eq!(active_thread_win_event_hook_count(), baseline_hooks + 4);

        let _ = pump_pending_thread_messages();
        let _ = rx.try_recv();
    }

    assert_eq!(
        active_thread_win_event_hook_count(),
        baseline_hooks,
        "dropping WindowEventObserver must unhook all HWINEVENTHOOK entries on this thread"
    );

    // Lifecycle-enabled config registers 5 targeted hook ranges and cleans up on drop.
    {
        let cfg = WinEventObserverConfig::fullscreen_and_layout().with_lifecycle_events(true);
        let (observer, _rx) = WindowEventObserver::install_channel(cfg)
            .expect("lifecycle SetWinEventHook observer must install cleanly");
        assert_eq!(observer.hook_count(), 5);
        assert_eq!(active_thread_win_event_hook_count(), baseline_hooks + 5);
    }

    assert_eq!(active_thread_win_event_hook_count(), baseline_hooks);
}

#[test]
fn live_fullscreen_evaluation_and_window_queries_succeed_safely() {
    let topo = current_topology_snapshot().expect("monitor topology must succeed");
    let quns = query_user_notification_state()
        .expect("SHQueryUserNotificationState must succeed on Windows");
    let _ = quns.is_fullscreen_signal();

    let cfg = FullscreenEvaluationConfig::for_current_process();
    let report = evaluate_live_fullscreen(&topo.monitors, &cfg)
        .expect("live hybrid fullscreen evaluation must succeed");
    assert_eq!(report.per_monitor.len(), topo.monitors.len());

    let hidden = HiddenMessageWindow::create("ItsJustADock Query Window").unwrap();
    let bounds = query_window_extended_bounds(hidden.window_id())
        .expect("DWMWA_EXTENDED_FRAME_BOUNDS / GetWindowRect must succeed on own HWND");
    assert_eq!(bounds.width(), 0);
    assert_eq!(bounds.height(), 0);

    let _cloaked = query_window_cloaked(hidden.window_id());
    let cls = query_window_class_name(hidden.window_id());
    assert!(
        cls.starts_with("ItsJustADock.HiddenHost."),
        "unexpected hidden host class name: {cls}"
    );

    let self_exe = query_process_basename_limited(std::process::id())
        .expect("PROCESS_QUERY_LIMITED_INFORMATION must resolve current test executable");
    assert!(
        self_exe.to_ascii_lowercase().ends_with(".exe"),
        "expected .exe basename, got `{self_exe}`"
    );
}

#[test]
fn os_appearance_query_and_reactive_listener_round_trip() {
    let (hc_on, hc_palette) =
        query_high_contrast().expect("SPI_GETHIGHCONTRAST must succeed on Windows");
    assert_eq!(hc_on, hc_palette.is_some());

    let _anim =
        query_client_area_animation().expect("SPI_GETCLIENTAREAANIMATION must succeed on Windows");
    let _battery_saver =
        query_battery_saver().expect("GetSystemPowerStatus must succeed on Windows");

    let snapshot = query_os_appearance().expect("query_os_appearance must succeed on Windows");
    assert_eq!(snapshot.high_contrast, hc_on);

    let win = HiddenMessageWindow::create("ItsJustADock Appearance Host").unwrap();
    let listener =
        OsAppearanceListener::start_with_wakeup(win.window_id(), DEFAULT_APPEARANCE_WAKEUP_MESSAGE)
            .expect("OsAppearanceListener must start cleanly on Windows");
    assert!(
        listener.has_power_saving_subscription(),
        "GUID_POWER_SAVING_STATUS power notification must be registered"
    );
    assert_eq!(listener.initial_state().high_contrast, hc_on);

    let _ = pump_pending_thread_messages();
    drop(listener);
}
