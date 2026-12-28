//! Deterministic Tier 1 cross-platform tests for `ijad-win32` (`P0-06`).
//!
//! These tests run identically on Linux and Windows (`x64` & `ARM64`) to verify
//! all platform-independent logic: UTF-16 encoding/surrogate-safe truncation,
//! Win32 command-line quoting, FFI panic containment, SID/SDDL & mutex naming,
//! Named Pipe path validation, EDID/GDI monitor topology merging, packaging
//! detection, tray v4 event decoding, and global hotkey VK/MOD translation.

use std::path::Path;

use ijad_core::{
    DpiScale, HighContrastPalette, HotkeyBinding, MonitorInfo, MonitorKey, OsAppearanceState,
    RectPx, ResolvedColorMode, Rgba8, ScreenEdge, TopologyFingerprint, WindowId,
};
use ijad_ipc::IpcEndpointConfig;
use ijad_win32::{
    AppearanceChangeReason, AppearanceTracker, AppearanceWindowMessageKind, AutoStartState,
    DEFAULT_MAX_PIPE_INSTANCES, DEFAULT_PIPE_BUFFER_BYTES, DEFAULT_TRAY_CALLBACK_MESSAGE,
    DEFAULT_WINDOWS_ACCENT, DWM_CLOAKED_APP_BIT, DWM_CLOAKED_INHERITED_BIT, DWM_CLOAKED_SHELL_BIT,
    DisplayTopologySnapshot, EdidTargetRecord, FullscreenEvaluationConfig, FullscreenReason,
    FullscreenTracker, GdiMonitorRecord, HotkeyConflictInfo, NamedPipeConfig,
    ObservedWindowSnapshot, PORTABLE_FLAG_FILE, PackagingKind, RawOsAppearanceInputs, RawSysColors,
    SINGLE_INSTANCE_MUTEX_PREFIX, TRAY_TOOLTIP_CAPACITY, TrayCallbackEvent, TrayCallbackKind,
    TrayIconConfig, UserNotificationState, WIN32_CHILDID_SELF, WIN32_EVENT_OBJECT_CREATE,
    WIN32_EVENT_OBJECT_HIDE, WIN32_EVENT_OBJECT_LOCATIONCHANGE, WIN32_EVENT_SYSTEM_FOREGROUND,
    WIN32_EVENT_SYSTEM_MINIMIZEEND, WIN32_EVENT_SYSTEM_MINIMIZESTART,
    WIN32_EVENT_SYSTEM_MOVESIZEEND, WIN32_HCF_HIGHCONTRASTON, WIN32_MOD_ALT, WIN32_MOD_CONTROL,
    WIN32_MOD_NOREPEAT, WIN32_MOD_SHIFT, WIN32_MOD_WIN, WIN32_OBJID_WINDOW,
    WIN32_PBT_POWERSETTINGCHANGE, WIN32_WINEVENT_OUTOFCONTEXT, WIN32_WINEVENT_SKIPOWNPROCESS,
    WIN32_WM_DWMCOLORIZATIONCOLORCHANGED, WIN32_WM_POWERBROADCAST, WIN32_WM_SETTINGCHANGE,
    WIN32_WM_SYSCOLORCHANGE, WIN32_WM_THEMECHANGED, Win32Error, WinEventObserverConfig,
    WinEventRange, WindowEventKind, build_run_command_line, canonicalize_sid, catch_ffi_panic,
    classify_appearance_window_message, classify_packaging, covers_monitor,
    evaluate_hybrid_fullscreen, extract_command_line_executable, format_win32_command_line,
    from_wide_null_terminated, has_intellihide_overlap, is_desktop_shell_class,
    is_ignored_system_class, is_relevant_setting_change_section, is_ui_color_light,
    is_window_cloaked, is_window_eligible_for_fullscreen, is_window_eligible_for_observation,
    map_key_name_to_vk, merge_monitor_snapshots, mutex_name_for_sid, owner_only_sddl_for_sid,
    parse_power_saving_status_payload, resolve_os_appearance, rgba_from_abgr_accent,
    rgba_from_colorref, should_breeze_defloat, should_dispatch_window_event, to_wide_null,
    translate_hotkey_binding, validate_mutex_name, validate_pipe_path, write_wide_truncating,
};

const SAMPLE_SID: &str = "S-1-5-21-3623811015-3361044348-30300820-1013";

// ---------------------------------------------------------------------------
// UTF-16 & Command-Line Quoting Tests
// ---------------------------------------------------------------------------

#[test]
fn wide_round_trip_ascii_unicode_and_rejects_interior_nul() {
    let encoded = to_wide_null("label", "ItsJustADock — Bahasa 🇮🇩").unwrap();
    assert_eq!(*encoded.last().unwrap(), 0);
    assert_eq!(
        from_wide_null_terminated(&encoded),
        "ItsJustADock — Bahasa 🇮🇩"
    );

    let err = to_wide_null("label", "bad\0value").unwrap_err();
    assert!(matches!(
        err,
        Win32Error::InvalidParameter { name: "label", .. }
    ));
}

#[test]
fn wide_truncating_preserves_surrogate_pairs_and_always_null_terminates() {
    // Emoji `😀` requires 2 UTF-16 code units (surrogate pair).
    // With N = 6, max non-NUL code units = 5 -> fits 2 emojis (4 units), NOT 3rd half-surrogate!
    let mut small = [0xFFFFu16; 6];
    let written = write_wide_truncating(&mut small, "😀😀😀");
    assert_eq!(written, 4);
    assert_eq!(small[4], 0);
    assert_eq!(small[5], 0);
    assert_eq!(from_wide_null_terminated(&small), "😀😀");

    // Tray tooltip capacity (128 u16 -> max 127 non-NUL units).
    let long_tip = "A".repeat(200);
    let mut tip_buf = [0u16; TRAY_TOOLTIP_CAPACITY];
    let tip_units = write_wide_truncating(&mut tip_buf, &long_tip);
    assert_eq!(tip_units, TRAY_TOOLTIP_CAPACITY - 1);
    assert_eq!(tip_buf[TRAY_TOOLTIP_CAPACITY - 1], 0);
    assert_eq!(from_wide_null_terminated(&tip_buf).len(), 127);

    // Interior NULs are stripped cleanly without truncating remaining text.
    let mut cleaned = [0u16; 16];
    let n = write_wide_truncating(&mut cleaned, "Hi\0Dock");
    assert_eq!(n, 6);
    assert_eq!(from_wide_null_terminated(&cleaned), "HiDock");

    // Degenerate buffer size 1 still stays NUL-terminated.
    let mut tiny = [0x1234u16; 1];
    assert_eq!(write_wide_truncating(&mut tiny, "hello"), 0);
    assert_eq!(tiny[0], 0);
}

#[test]
fn win32_command_line_quoting_and_extraction() {
    let cmd = format_win32_command_line(
        r"C:\Program Files\ItsJustADock\itsjustadock.exe",
        &["--minimized", "--profile", r"Work Profile\", r#"say "hi""#],
    )
    .unwrap();

    assert_eq!(
        cmd,
        r#""C:\Program Files\ItsJustADock\itsjustadock.exe" --minimized --profile "Work Profile\\" "say \"hi\"""#
    );
    assert_eq!(
        extract_command_line_executable(&cmd),
        Some(r"C:\Program Files\ItsJustADock\itsjustadock.exe")
    );
    assert_eq!(
        extract_command_line_executable(r"C:\Apps\dock.exe --quiet"),
        Some(r"C:\Apps\dock.exe")
    );

    // Control characters and quotes inside executable path are rejected.
    assert!(format_win32_command_line("", &[]).is_err());
    assert!(format_win32_command_line(r#"C:\bad"exe.exe"#, &[]).is_err());
    assert!(format_win32_command_line("C:\\app.exe\r\nmalicious", &[]).is_err());
    assert!(format_win32_command_line("C:\\app.exe", &["--ok", "bad\narg"]).is_err());
    assert!(format_win32_command_line("C:\\app.exe", &["bad\0arg"]).is_err());
}

// ---------------------------------------------------------------------------
// FFI Panic Containment Tests
// ---------------------------------------------------------------------------

#[test]
fn catch_ffi_panic_returns_value_and_contains_panics() {
    let ok = catch_ffi_panic(-1, || 42);
    assert_eq!(ok, 42);

    let recovered = catch_ffi_panic(-1, || -> i32 {
        panic!("simulated Rust panic inside Win32 callback");
    });
    assert_eq!(recovered, -1);
}

// ---------------------------------------------------------------------------
// SID, SDDL, Named Pipe Config & Mutex Naming Tests
// ---------------------------------------------------------------------------

#[test]
fn sid_canonicalization_sddl_and_mutex_name() {
    let lower_sid = SAMPLE_SID.to_ascii_lowercase();
    assert_eq!(canonicalize_sid(&lower_sid).unwrap(), SAMPLE_SID);
    assert_eq!(
        owner_only_sddl_for_sid(&lower_sid).unwrap(),
        format!("D:(A;;GA;;;OW)(A;;GA;;;{SAMPLE_SID})")
    );

    let mutex_name = mutex_name_for_sid(&lower_sid).unwrap();
    assert_eq!(
        mutex_name,
        format!("{SINGLE_INSTANCE_MUTEX_PREFIX}{SAMPLE_SID}")
    );

    // Reject SDDL injection attempts.
    assert!(owner_only_sddl_for_sid("S-1-5-21-1)(A;;GA;;;WD)").is_err());
    assert!(mutex_name_for_sid("S-1-5-21-1\\evil").is_err());
}

#[test]
fn named_pipe_path_and_config_validation() {
    let endpoint = IpcEndpointConfig::for_user_sid(SAMPLE_SID).unwrap();
    let cfg = NamedPipeConfig::from_endpoint(&endpoint)
        .with_buffer_bytes(1024, 128 * 1024)
        .with_max_instances(0)
        .with_reject_existing_server(false);

    assert_eq!(cfg.pipe_name(), endpoint.pipe_name());
    assert_eq!(cfg.sddl(), endpoint.sddl());
    assert_eq!(cfg.in_buffer_bytes(), 4096); // Clamped up to minimum 4096.
    assert_eq!(cfg.out_buffer_bytes(), 128 * 1024);
    assert_eq!(cfg.max_instances(), 1); // Clamped up from 0 to 1.
    assert!(!cfg.reject_existing_server());

    let default_cfg = NamedPipeConfig::from_endpoint(&endpoint);
    assert_eq!(default_cfg.in_buffer_bytes(), DEFAULT_PIPE_BUFFER_BYTES);
    assert_eq!(default_cfg.max_instances(), DEFAULT_MAX_PIPE_INSTANCES);
    assert!(default_cfg.reject_existing_server());

    assert!(validate_pipe_path(r"\\.\pipe\itsjustadock-test-1").is_ok());
    assert!(validate_pipe_path(r"\\remote-host\pipe\itsjustadock").is_err());
    assert!(validate_pipe_path(r"\\.\pipe\").is_err());
    assert!(validate_pipe_path(r"\\.\pipe\nested\path").is_err());
    assert!(validate_pipe_path(r"\\.\pipe\bad*glob").is_err());
    assert!(validate_pipe_path(&format!(r"\\.\pipe\{}", "a".repeat(260))).is_err());

    assert!(NamedPipeConfig::custom(r"\\.\pipe\ok", "   ").is_err());
}

#[test]
fn mutex_name_validation_enforces_namespace_and_bounds() {
    assert!(validate_mutex_name(r"Local\ItsJustADock.Test").is_ok());
    assert!(validate_mutex_name(r"Global\ItsJustADock.Test").is_ok());
    assert!(validate_mutex_name("PlainMutexName").is_ok());

    assert!(validate_mutex_name("").is_err());
    assert!(validate_mutex_name(r"Local\").is_err());
    assert!(validate_mutex_name(r"Local\nested\bad").is_err());
    assert!(validate_mutex_name("bad\0name").is_err());
    assert!(validate_mutex_name(&"x".repeat(261)).is_err());
}

// ---------------------------------------------------------------------------
// EDID / Display Topology Correlation Tests
// ---------------------------------------------------------------------------

#[test]
fn edid_monitor_merge_survives_gdi_display_renumbering() {
    let gdi_before = vec![
        GdiMonitorRecord {
            gdi_device_name: r"\\.\DISPLAY1".to_owned(),
            is_primary: true,
            bounds_px: RectPx::new(0, 0, 3840, 2160),
            work_area_px: RectPx::new(0, 0, 3840, 2088),
            dpi: DpiScale::from_dpi(144),
        },
        GdiMonitorRecord {
            gdi_device_name: r"\\.\DISPLAY2".to_owned(),
            is_primary: false,
            bounds_px: RectPx::new(3840, 0, 5760, 1080),
            work_area_px: RectPx::new(3840, 0, 5760, 1040),
            dpi: DpiScale::from_dpi(96),
        },
    ];
    let edid_before = vec![
        EdidTargetRecord {
            view_gdi_device_name: r"\\.\display1".to_owned(),
            monitor_device_path:
                r"\\?\DISPLAY#GSM5B9F#5&12345678&0&UID4352#{e6f07b5f-ee97-4a90-b076-33f57bf4eaa7}"
                    .to_owned(),
            friendly_name: "LG UltraFine 27".to_owned(),
        },
        EdidTargetRecord {
            view_gdi_device_name: r"\\.\DISPLAY2".to_owned(),
            monitor_device_path:
                r"\\?\DISPLAY#DELA123#5&87654321&0&UID4353#{e6f07b5f-ee97-4a90-b076-33f57bf4eaa7}"
                    .to_owned(),
            friendly_name: "Dell U2424H".to_owned(),
        },
    ];

    // Simulate Windows renumbering DISPLAY1 <-> DISPLAY4 after sleep/undock.
    let gdi_after = vec![
        GdiMonitorRecord {
            gdi_device_name: r"\\.\DISPLAY4".to_owned(),
            is_primary: false,
            bounds_px: RectPx::new(3840, 0, 5760, 1080),
            work_area_px: RectPx::new(3840, 0, 5760, 1040),
            dpi: DpiScale::from_dpi(96),
        },
        GdiMonitorRecord {
            gdi_device_name: r"\\.\DISPLAY3".to_owned(),
            is_primary: true,
            bounds_px: RectPx::new(0, 0, 3840, 2160),
            work_area_px: RectPx::new(0, 0, 3840, 2088),
            dpi: DpiScale::from_dpi(144),
        },
    ];
    let edid_after = vec![
        EdidTargetRecord {
            view_gdi_device_name: r"\\.\DISPLAY3".to_owned(),
            monitor_device_path:
                r"\\?\DISPLAY#GSM5B9F#5&12345678&0&UID4352#{e6f07b5f-ee97-4a90-b076-33f57bf4eaa7}"
                    .to_owned(),
            friendly_name: "LG UltraFine 27".to_owned(),
        },
        EdidTargetRecord {
            view_gdi_device_name: r"\\.\DISPLAY4".to_owned(),
            monitor_device_path:
                r"\\?\DISPLAY#DELA123#5&87654321&0&UID4353#{e6f07b5f-ee97-4a90-b076-33f57bf4eaa7}"
                    .to_owned(),
            friendly_name: "Dell U2424H".to_owned(),
        },
    ];

    let snap_before =
        DisplayTopologySnapshot::from_monitors(merge_monitor_snapshots(&gdi_before, &edid_before));
    let snap_after =
        DisplayTopologySnapshot::from_monitors(merge_monitor_snapshots(&gdi_after, &edid_after));

    assert_eq!(snap_before.fingerprint, snap_after.fingerprint);
    assert_eq!(snap_before.monitors, snap_after.monitors);
    assert!(snap_before.monitors[0].is_primary);
    assert_eq!(snap_before.monitors[0].friendly_name, "LG UltraFine 27");
    assert_eq!(snap_before.monitors[1].friendly_name, "Dell U2424H");
    assert_eq!(
        snap_before.fingerprint,
        TopologyFingerprint::from_monitors(&snap_before.monitors)
    );
}

#[test]
fn edid_monitor_merge_handles_headless_virtual_displays_without_edid() {
    let gdi = vec![
        GdiMonitorRecord {
            gdi_device_name: r"\\.\DISPLAY1".to_owned(),
            is_primary: true,
            bounds_px: RectPx::new(0, 0, 1920, 1080),
            work_area_px: RectPx::new(0, 0, 1920, 1040),
            dpi: DpiScale::STANDARD,
        },
        GdiMonitorRecord {
            gdi_device_name: String::new(),
            is_primary: false,
            bounds_px: RectPx::new(1920, 0, 3840, 1080),
            work_area_px: RectPx::new(1920, 0, 3840, 1080),
            dpi: DpiScale::STANDARD,
        },
    ];

    let merged = merge_monitor_snapshots(&gdi, &[]);
    assert_eq!(merged.len(), 2);
    assert_eq!(merged[0].key, MonitorKey::new(r"GDI:\\.\DISPLAY1").unwrap());
    assert_eq!(merged[0].friendly_name, "Display 1");
    assert_eq!(merged[1].key, MonitorKey::new("VIRTUAL:1").unwrap());
    assert_eq!(merged[1].friendly_name, "Display 2");
}

// ---------------------------------------------------------------------------
// Packaging & Auto-Start Classification Tests
// ---------------------------------------------------------------------------

#[test]
fn packaging_classification_prioritizes_msix_then_portable_then_win32() {
    let temp_dir = std::env::temp_dir().join(format!("ijad_win32_pkg_test_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&temp_dir);
    std::fs::create_dir_all(&temp_dir).unwrap();

    // Unpackaged without portable.flag -> Win32Unpackaged
    assert_eq!(
        classify_packaging(Some(&temp_dir), None),
        PackagingKind::Win32Unpackaged
    );

    // Create portable.flag -> Portable
    std::fs::write(temp_dir.join(PORTABLE_FLAG_FILE), b"").unwrap();
    let portable = classify_packaging(Some(&temp_dir), None);
    assert_eq!(portable, PackagingKind::Portable);
    assert!(portable.is_portable());
    assert!(!portable.is_msix());

    // MSIX package identity overrides portable.flag
    let msix = classify_packaging(
        Some(&temp_dir),
        Some("ItsJustADock.ItsJustADock_0.1.0.0_x64__8wekyb3d8bbwe".to_owned()),
    );
    assert!(msix.is_msix());
    assert!(!msix.is_portable());

    let _ = std::fs::remove_dir_all(&temp_dir);

    assert!(AutoStartState::Enabled.is_enabled());
    assert!(AutoStartState::EnabledByPolicy.is_enabled());
    assert!(!AutoStartState::Disabled.is_enabled());
    assert!(!AutoStartState::DisabledByUser.is_enabled());
    assert!(!AutoStartState::DisabledByPolicy.is_enabled());
    assert!(!AutoStartState::Unsupported.is_enabled());

    let run_cmd = build_run_command_line(
        Path::new(r"C:\Users\Alice\AppData\Local\ItsJustADock\itsjustadock.exe"),
        &["--tray"],
    )
    .unwrap();
    assert_eq!(
        run_cmd,
        r#""C:\Users\Alice\AppData\Local\ItsJustADock\itsjustadock.exe" --tray"#
    );
}

// ---------------------------------------------------------------------------
// System Tray v4 Callback Parsing Tests
// ---------------------------------------------------------------------------

#[test]
fn tray_v4_callback_decodes_events_and_negative_multimonitor_coords() {
    let x: i16 = -1440;
    let y: i16 = -32;
    let wparam = (usize::from(x as u16)) | (usize::from(y as u16) << 16);

    let icon_id: u16 = 7;
    let lparam_ctx = (TrayCallbackEvent::MSG_CONTEXT_MENU as isize) | ((icon_id as isize) << 16);
    let evt = TrayCallbackEvent::parse_v4(wparam, lparam_ctx);
    assert_eq!(evt.kind, TrayCallbackKind::ContextMenu);
    assert_eq!(evt.icon_id, 7);
    assert_eq!(evt.anchor_x, -1440);
    assert_eq!(evt.anchor_y, -32);

    let lparam_select = (TrayCallbackEvent::MSG_NIN_SELECT as isize) | (1isize << 16);
    assert_eq!(
        TrayCallbackEvent::parse_v4(0, lparam_select).kind,
        TrayCallbackKind::Select
    );

    let lparam_key = (TrayCallbackEvent::MSG_NIN_KEYSELECT as isize) | (1isize << 16);
    assert_eq!(
        TrayCallbackEvent::parse_v4(0, lparam_key).kind,
        TrayCallbackKind::KeySelect
    );

    let cfg = TrayIconConfig::new(WindowId(1234), 1, "ItsJustADock")
        .with_callback_message(DEFAULT_TRAY_CALLBACK_MESSAGE + 5)
        .with_guid([1u8; 16]);
    assert_eq!(cfg.callback_message, DEFAULT_TRAY_CALLBACK_MESSAGE + 5);
    assert_eq!(cfg.guid, Some([1u8; 16]));
}

// ---------------------------------------------------------------------------
// Global Hotkey Translation Tests
// ---------------------------------------------------------------------------

#[test]
fn hotkey_translation_maps_default_chords_function_keys_and_rejects_unknown() {
    let dock = HotkeyBinding::parse("Win+Alt+D").unwrap();
    let dock_chord = translate_hotkey_binding(&dock).unwrap();
    assert_eq!(
        dock_chord.modifiers,
        WIN32_MOD_WIN | WIN32_MOD_ALT | WIN32_MOD_NOREPEAT
    );
    assert_eq!(dock_chord.vk, u32::from(b'D'));

    let settings = HotkeyBinding::parse("Win+Alt+Comma").unwrap();
    let settings_chord = translate_hotkey_binding(&settings).unwrap();
    assert_eq!(settings_chord.vk, 0xBC);

    let f24 = HotkeyBinding::parse("Ctrl+Shift+F24").unwrap();
    let f24_chord = translate_hotkey_binding(&f24).unwrap();
    assert_eq!(
        f24_chord.modifiers,
        WIN32_MOD_CONTROL | WIN32_MOD_SHIFT | WIN32_MOD_NOREPEAT
    );
    assert_eq!(f24_chord.vk, 0x87);

    assert_eq!(map_key_name_to_vk("F1"), Some(0x70));
    assert_eq!(map_key_name_to_vk("F12"), Some(0x7B));
    assert_eq!(map_key_name_to_vk("F25"), None);
    assert_eq!(map_key_name_to_vk("0"), Some(0x30));
    assert_eq!(map_key_name_to_vk("9"), Some(0x39));
    assert_eq!(map_key_name_to_vk("Period"), Some(0xBE));
    assert_eq!(map_key_name_to_vk("Space"), Some(0x20));

    let unknown = HotkeyBinding::parse("Ctrl+NonExistentKey").unwrap();
    let err = translate_hotkey_binding(&unknown).unwrap_err();
    assert!(matches!(err, Win32Error::UnsupportedHotkeyKey { .. }));

    let conflict_info = HotkeyConflictInfo {
        id: 1,
        action: "toggle_dock".to_owned(),
        binding: dock,
        chord: dock_chord,
        reason: "already registered by another application".to_owned(),
    };
    let ipc = conflict_info.to_ipc_conflict();
    assert_eq!(ipc.action, "toggle_dock");
    assert_eq!(ipc.binding, "Win+Alt+D");
    assert_eq!(ipc.reason, "already registered by another application");
}

// ---------------------------------------------------------------------------
// P0-07: Hybrid Per-Monitor Fullscreen, Cloak Filtering & Shared Consumers
// ---------------------------------------------------------------------------

fn sample_dual_monitors() -> Vec<MonitorInfo> {
    let Ok(m1) = MonitorKey::new("EDID:PRIMARY_4K") else {
        unreachable!("hardcoded valid MonitorKey")
    };
    let Ok(m2) = MonitorKey::new("EDID:SECONDARY_1080P") else {
        unreachable!("hardcoded valid MonitorKey")
    };
    vec![
        MonitorInfo {
            key: m1,
            friendly_name: "Primary 4K".to_owned(),
            is_primary: true,
            bounds_px: RectPx::new(0, 0, 3840, 2160),
            work_area_px: RectPx::new(0, 0, 3840, 2088),
            dpi: DpiScale::from_dpi(144),
        },
        MonitorInfo {
            key: m2,
            friendly_name: "Secondary 1080p".to_owned(),
            is_primary: false,
            bounds_px: RectPx::new(3840, 0, 5760, 1080),
            work_area_px: RectPx::new(3840, 0, 5760, 1040),
            dpi: DpiScale::from_dpi(96),
        },
    ]
}

fn sample_window(
    hwnd: u64,
    pid: u32,
    class_name: &str,
    bounds: RectPx,
    monitor_key: Option<&MonitorKey>,
) -> ObservedWindowSnapshot {
    ObservedWindowSnapshot {
        hwnd: WindowId(hwnd),
        process_id: pid,
        class_name: class_name.to_owned(),
        process_name: None,
        visible: true,
        minimized: false,
        maximized: false,
        cloaked: 0,
        is_tool_window: false,
        extended_frame_bounds: bounds,
        monitor_key: monitor_key.cloned(),
        is_foreground: false,
    }
}

#[test]
fn fullscreen_cloak_self_tool_and_shell_class_filtering() {
    let monitors = sample_dual_monitors();
    let cfg = FullscreenEvaluationConfig::new(9000).with_ignored_window(WindowId(777));

    assert!(is_desktop_shell_class("Progman"));
    assert!(is_desktop_shell_class("workerw"));
    assert!(!is_desktop_shell_class("Shell_TrayWnd"));
    assert!(is_ignored_system_class("Shell_TrayWnd"));
    assert!(is_ignored_system_class("Shell_SecondaryTrayWnd"));
    assert!(!is_ignored_system_class("Chrome_WidgetWin_1"));

    assert!(!is_window_cloaked(0));
    assert!(is_window_cloaked(DWM_CLOAKED_APP_BIT));
    assert!(is_window_cloaked(DWM_CLOAKED_SHELL_BIT));
    assert!(is_window_cloaked(DWM_CLOAKED_INHERITED_BIT));

    let full_primary = monitors[0].bounds_px;
    let m1 = &monitors[0].key;

    let mut progman = sample_window(1, 100, "Progman", full_primary, Some(m1));
    progman.is_foreground = true;

    let workerw = sample_window(2, 100, "WorkerW", full_primary, Some(m1));
    let taskbar = sample_window(3, 100, "Shell_TrayWnd", full_primary, Some(m1));
    let self_win = sample_window(4, 9000, "ItsJustADock.Overlay", full_primary, Some(m1));
    let ignored_hwnd = sample_window(777, 200, "CustomOverlay", full_primary, Some(m1));

    let mut cloaked_vd = sample_window(5, 300, "Chrome_WidgetWin_1", full_primary, Some(m1));
    cloaked_vd.cloaked = DWM_CLOAKED_SHELL_BIT;

    let mut cloaked_uwp = sample_window(6, 301, "ApplicationFrameWindow", full_primary, Some(m1));
    cloaked_uwp.cloaked = DWM_CLOAKED_APP_BIT;

    let mut minimized = sample_window(7, 302, "GameWindow", full_primary, Some(m1));
    minimized.minimized = true;

    let mut hidden = sample_window(8, 303, "GameWindow", full_primary, Some(m1));
    hidden.visible = false;

    let mut tool_win = sample_window(9, 304, "ScreenOverlay", full_primary, Some(m1));
    tool_win.is_tool_window = true;

    let windows = vec![
        progman,
        workerw,
        taskbar,
        self_win,
        ignored_hwnd,
        cloaked_vd,
        cloaked_uwp,
        minimized,
        hidden,
        tool_win,
    ];

    for w in &windows {
        assert!(
            !is_window_eligible_for_observation(w, &cfg),
            "window {:?} ({}) must be filtered out",
            w.hwnd,
            w.class_name
        );
        assert!(!is_window_eligible_for_fullscreen(w, &cfg));
    }

    // Even if `QUNS_BUSY` lingers while focus is on `Progman`, do not falsely pause.
    let report = evaluate_hybrid_fullscreen(&monitors, &windows, UserNotificationState::Busy, &cfg);
    assert!(!report.any_active());
    assert!(!report.is_monitor_fullscreen(m1));
    assert!(!report.is_monitor_fullscreen(&monitors[1].key));
}

#[test]
fn hybrid_per_monitor_fullscreen_isolates_monitors_and_honors_whitelist() {
    let monitors = sample_dual_monitors();
    let m1 = &monitors[0].key;
    let m2 = &monitors[1].key;

    let cfg = FullscreenEvaluationConfig::new(9000)
        .with_whitelisted_process("obs64.exe")
        .with_whitelisted_class("WallpaperEngineCanvas")
        .with_edge_tolerance_px(1);

    // 1. Borderless fullscreen video on Monitor 2 (1 px DPI rounding tolerance):
    //    Monitor 2 pauses; Monitor 1 stays active/unpaused.
    let mut browser_m2 = sample_window(
        101,
        4000,
        "Chrome_WidgetWin_1",
        RectPx::new(3841, 0, 5759, 1080),
        Some(m2),
    );
    browser_m2.is_foreground = true;

    assert!(covers_monitor(
        browser_m2.extended_frame_bounds,
        monitors[1].bounds_px,
        cfg.edge_tolerance_px
    ));
    assert!(!covers_monitor(
        browser_m2.extended_frame_bounds,
        monitors[1].bounds_px,
        0
    ));

    let report = evaluate_hybrid_fullscreen(
        &monitors,
        &[browser_m2.clone()],
        UserNotificationState::AcceptsNotifications,
        &cfg,
    );
    assert!(report.any_active());
    assert!(!report.is_monitor_fullscreen(m1));
    assert!(report.is_monitor_fullscreen(m2));
    assert_eq!(
        report.state_for(m2).unwrap().reason,
        FullscreenReason::GeometricBorderless
    );
    assert_eq!(
        report.state_for(m2).unwrap().trigger_window,
        Some(WindowId(101))
    );

    // 2. Exclusive D3D + geometric coverage on Monitor 2 -> `FullscreenReason::Both`.
    let report_both = evaluate_hybrid_fullscreen(
        &monitors,
        &[browser_m2],
        UserNotificationState::RunningD3dFullScreen,
        &cfg,
    );
    assert!(!report_both.is_monitor_fullscreen(m1));
    assert!(report_both.is_monitor_fullscreen(m2));
    assert_eq!(
        report_both.state_for(m2).unwrap().reason,
        FullscreenReason::Both
    );

    // 3. Exclusive D3D / Presentation Mode with no mapped foreground HWND -> primary fallback.
    let report_pres = evaluate_hybrid_fullscreen(
        &monitors,
        &[],
        UserNotificationState::PresentationMode,
        &cfg,
    );
    assert!(report_pres.is_monitor_fullscreen(m1));
    assert!(!report_pres.is_monitor_fullscreen(m2));
    assert_eq!(
        report_pres.state_for(m1).unwrap().reason,
        FullscreenReason::UserNotificationState
    );

    // 4. Whitelisted process (`OBS64.EXE`, case-insensitive) covering Monitor 1
    //    must NOT trigger fullscreen auto-pause even with `QUNS_BUSY`.
    let mut obs = sample_window(
        102,
        5000,
        "Qt653QWindowIcon",
        monitors[0].bounds_px,
        Some(m1),
    );
    obs.process_name = Some("OBS64.EXE".to_owned());
    obs.is_foreground = true;

    let report_whitelisted =
        evaluate_hybrid_fullscreen(&monitors, &[obs], UserNotificationState::Busy, &cfg);
    assert!(!report_whitelisted.any_active());

    // 5. Whitelisted class covering Monitor 2 must also be exempted.
    let wallpaper_app = sample_window(
        103,
        5001,
        "wallpaperenginecanvas",
        monitors[1].bounds_px,
        Some(m2),
    );
    let report_cls = evaluate_hybrid_fullscreen(
        &monitors,
        &[wallpaper_app],
        UserNotificationState::AcceptsNotifications,
        &cfg,
    );
    assert!(!report_cls.any_active());
}

#[test]
fn fullscreen_tracker_emits_only_transitions_and_resumes_unplugged_monitors() {
    let monitors = sample_dual_monitors();
    let m1 = monitors[0].key.clone();
    let m2 = monitors[1].key.clone();
    let cfg = FullscreenEvaluationConfig::new(9000);
    let mut tracker = FullscreenTracker::new();

    // Initial idle state emits no transitions.
    let idle = evaluate_hybrid_fullscreen(
        &monitors,
        &[],
        UserNotificationState::AcceptsNotifications,
        &cfg,
    );
    assert!(tracker.update(&idle).is_empty());
    assert!(!tracker.any_fullscreen());

    // Monitor 2 enters fullscreen -> exactly 1 transition.
    let game_m2 = sample_window(200, 6000, "UnrealWindow", monitors[1].bounds_px, Some(&m2));
    let active_m2 = evaluate_hybrid_fullscreen(
        &monitors,
        &[game_m2],
        UserNotificationState::AcceptsNotifications,
        &cfg,
    );
    let t1 = tracker.update(&active_m2);
    assert_eq!(t1.len(), 1);
    assert_eq!(t1[0].monitor_key, m2);
    assert!(t1[0].active);
    assert!(tracker.any_fullscreen());
    assert!(!tracker.is_monitor_fullscreen(&m1));
    assert!(tracker.is_monitor_fullscreen(&m2));

    // Repeated identical evaluation emits 0 transitions (anti-churn).
    assert!(tracker.update(&active_m2).is_empty());

    // Unplugging Monitor 2 while fullscreen emits `active = false` so timers resume.
    let only_m1 = evaluate_hybrid_fullscreen(
        &monitors[..1],
        &[],
        UserNotificationState::AcceptsNotifications,
        &cfg,
    );
    let t2 = tracker.update(&only_m1);
    assert_eq!(t2.len(), 1);
    assert_eq!(t2[0].monitor_key, m2);
    assert!(!t2[0].active);
    assert!(!tracker.any_fullscreen());
}

#[test]
fn shared_observer_intellihide_and_breeze_auto_defloat_consumers() {
    let monitors = sample_dual_monitors();
    let m1 = &monitors[0];
    let cfg = FullscreenEvaluationConfig::new(9000);
    let bottom_dock_rect = RectPx::new(1420, 2000, 2420, 2080);

    // Floating centered window does not overlap dock and does not trigger Breeze Auto De-Float.
    let floating = sample_window(
        300,
        7000,
        "Notepad",
        RectPx::new(500, 300, 1500, 1200),
        Some(&m1.key),
    );
    assert!(!has_intellihide_overlap(
        std::slice::from_ref(&floating),
        bottom_dock_rect,
        &m1.key,
        &cfg
    ));
    assert!(!should_breeze_defloat(
        &[floating],
        m1,
        ScreenEdge::Bottom,
        &cfg
    ));

    // Overlapping window triggers Intellihide; cloaked copy does not.
    let overlapping = sample_window(
        301,
        7001,
        "Notepad",
        RectPx::new(1200, 1500, 2200, 2050),
        Some(&m1.key),
    );
    assert!(has_intellihide_overlap(
        std::slice::from_ref(&overlapping),
        bottom_dock_rect,
        &m1.key,
        &cfg
    ));
    let mut cloaked_overlap = overlapping;
    cloaked_overlap.cloaked = DWM_CLOAKED_SHELL_BIT;
    assert!(!has_intellihide_overlap(
        &[cloaked_overlap],
        bottom_dock_rect,
        &m1.key,
        &cfg
    ));

    // Maximized window on Monitor 1 triggers Breeze Auto De-Float on any edge.
    let mut maximized = sample_window(
        302,
        7002,
        "Code",
        RectPx::new(0, 0, 3840, 2088),
        Some(&m1.key),
    );
    maximized.maximized = true;
    assert!(should_breeze_defloat(
        &[maximized],
        m1,
        ScreenEdge::Bottom,
        &cfg
    ));

    // Half-screen window snapped to the right edge triggers Breeze Auto De-Float
    // on Right and Bottom edges, but NOT on the Left edge.
    let right_snapped = sample_window(
        303,
        7003,
        "Code",
        RectPx::new(1920, 0, 3840, 2088),
        Some(&m1.key),
    );
    assert!(should_breeze_defloat(
        std::slice::from_ref(&right_snapped),
        m1,
        ScreenEdge::Right,
        &cfg
    ));
    assert!(should_breeze_defloat(
        std::slice::from_ref(&right_snapped),
        m1,
        ScreenEdge::Bottom,
        &cfg
    ));
    assert!(!should_breeze_defloat(
        &[right_snapped],
        m1,
        ScreenEdge::Left,
        &cfg
    ));
}

#[test]
fn win_event_config_ranges_flags_and_o1_callback_prefilter() {
    let default_cfg = WinEventObserverConfig::default();
    assert_eq!(
        default_cfg.win32_flags(),
        WIN32_WINEVENT_OUTOFCONTEXT | WIN32_WINEVENT_SKIPOWNPROCESS
    );
    assert_eq!(
        default_cfg.hook_ranges(),
        vec![
            WinEventRange::single(WIN32_EVENT_SYSTEM_FOREGROUND),
            WinEventRange::single(WIN32_EVENT_SYSTEM_MOVESIZEEND),
            WinEventRange::new(
                WIN32_EVENT_SYSTEM_MINIMIZESTART,
                WIN32_EVENT_SYSTEM_MINIMIZEEND
            ),
            WinEventRange::single(WIN32_EVENT_OBJECT_LOCATIONCHANGE),
        ]
    );

    let with_lifecycle = default_cfg
        .with_lifecycle_events(true)
        .with_skip_own_process(false);
    assert_eq!(with_lifecycle.win32_flags(), WIN32_WINEVENT_OUTOFCONTEXT);
    assert_eq!(with_lifecycle.hook_ranges().len(), 5);
    assert!(with_lifecycle.hook_ranges().contains(&WinEventRange::new(
        WIN32_EVENT_OBJECT_CREATE,
        WIN32_EVENT_OBJECT_HIDE
    )));

    assert_eq!(
        WindowEventKind::from_raw(WIN32_EVENT_SYSTEM_FOREGROUND),
        WindowEventKind::ForegroundChanged
    );
    assert_eq!(
        WindowEventKind::from_raw(WIN32_EVENT_OBJECT_LOCATIONCHANGE),
        WindowEventKind::LocationChanged
    );

    // Reject null HWND, caret/cursor object IDs, and child IDs in O(1).
    assert!(!should_dispatch_window_event(
        0,
        WIN32_OBJID_WINDOW,
        WIN32_CHILDID_SELF,
        WindowEventKind::ForegroundChanged,
        true,
        true
    ));
    assert!(!should_dispatch_window_event(
        100,
        -8, // OBJID_CARET
        WIN32_CHILDID_SELF,
        WindowEventKind::LocationChanged,
        true,
        true
    ));
    assert!(!should_dispatch_window_event(
        100,
        WIN32_OBJID_WINDOW,
        3,
        WindowEventKind::LocationChanged,
        true,
        true
    ));

    // Scoped `EVENT_OBJECT_LOCATIONCHANGE` filters background non-maximized HWNDs.
    assert!(!should_dispatch_window_event(
        100,
        WIN32_OBJID_WINDOW,
        WIN32_CHILDID_SELF,
        WindowEventKind::LocationChanged,
        true,
        false
    ));
    assert!(should_dispatch_window_event(
        100,
        WIN32_OBJID_WINDOW,
        WIN32_CHILDID_SELF,
        WindowEventKind::LocationChanged,
        true,
        true
    ));
    assert!(should_dispatch_window_event(
        100,
        WIN32_OBJID_WINDOW,
        WIN32_CHILDID_SELF,
        WindowEventKind::ForegroundChanged,
        true,
        false
    ));
}

// ---------------------------------------------------------------------------
// P0-07: Reactive OS Appearance, High Contrast, Transparency & Battery Saver
// ---------------------------------------------------------------------------

#[test]
fn os_appearance_resolution_covers_dark_light_accent_high_contrast_motion_and_power() {
    // Microsoft `UISettings` light-background formula (`5G + 2R + B > 1024`).
    assert!(!is_ui_color_light(0, 0, 0));
    assert!(!is_ui_color_light(32, 32, 32));
    assert!(is_ui_color_light(255, 255, 255));
    assert!(is_ui_color_light(243, 243, 243));

    // Win32 COLORREF (0x00BBGGRR) & DWM AccentColor (0xAABBGGRR) byte order.
    assert_eq!(
        rgba_from_colorref(0x00D4_7800),
        Rgba8::rgb(0x00, 0x78, 0xD4)
    );
    assert_eq!(
        rgba_from_abgr_accent(0xFFD4_7800),
        Rgba8::rgb(0x00, 0x78, 0xD4)
    );

    // 1. Default empty inputs fall back safely.
    let fallback = resolve_os_appearance(&RawOsAppearanceInputs::default());
    assert_eq!(fallback.color_mode, ResolvedColorMode::Dark);
    assert_eq!(fallback.accent_color, DEFAULT_WINDOWS_ACCENT);
    assert!(!fallback.high_contrast);
    assert_eq!(fallback.high_contrast_palette, None);
    assert!(!fallback.reduced_motion);
    assert!(fallback.transparency_enabled);
    assert!(!fallback.battery_saver);

    // 2. Registry + SPI fallbacks when WinRT `UISettings` is absent.
    let from_registry = resolve_os_appearance(&RawOsAppearanceInputs {
        registry_apps_use_light_theme: Some(1),
        dwm_accent_abgr: Some(0xFF42_85F4),
        spi_client_area_animation: Some(false),
        registry_enable_transparency: Some(0),
        battery_saver_flag: Some(1),
        ..RawOsAppearanceInputs::default()
    });
    assert_eq!(from_registry.color_mode, ResolvedColorMode::Light);
    assert_eq!(from_registry.accent_color, Rgba8::rgb(0xF4, 0x85, 0x42));
    assert!(from_registry.reduced_motion);
    assert!(!from_registry.transparency_enabled);
    assert!(from_registry.battery_saver);

    // 3. WinRT `UISettings` takes priority + High Contrast populates `GetSysColor` palette.
    let hc_state = resolve_os_appearance(&RawOsAppearanceInputs {
        ui_background_rgb: Some((0, 0, 0)),
        registry_apps_use_light_theme: Some(1), // overridden by UISettings
        ui_accent_rgba: Some(Rgba8::rgba(0x10, 0x90, 0xE0, 0x80)), // forced opaque
        high_contrast_flags: Some(WIN32_HCF_HIGHCONTRASTON),
        sys_colors: Some(RawSysColors {
            window_bg: 0x0000_0000,
            window_text: 0x00FF_FFFF,
            highlight: 0x00FF_FF00,
            highlight_text: 0x0000_0000,
            border: 0x0000_FF00,
        }),
        ui_animations_enabled: Some(true),
        ui_advanced_effects_enabled: Some(false),
        registry_enable_transparency: Some(1),
        battery_saver_flag: Some(0),
        ..RawOsAppearanceInputs::default()
    });
    assert_eq!(hc_state.color_mode, ResolvedColorMode::Dark);
    assert_eq!(hc_state.accent_color, Rgba8::rgb(0x10, 0x90, 0xE0));
    assert!(hc_state.high_contrast);
    assert_eq!(
        hc_state.high_contrast_palette,
        Some(HighContrastPalette {
            window_bg: Rgba8::rgb(0, 0, 0),
            window_text: Rgba8::rgb(255, 255, 255),
            highlight: Rgba8::rgb(0, 255, 255),
            highlight_text: Rgba8::rgb(0, 0, 0),
            border: Rgba8::rgb(0, 255, 0),
        })
    );
    assert!(!hc_state.reduced_motion);
    assert!(!hc_state.transparency_enabled); // disabled by AdvancedEffectsEnabled = false
    assert!(!hc_state.battery_saver);
}

#[test]
fn appearance_message_classifiers_power_payload_and_tracker_deduplication() {
    assert_eq!(
        classify_appearance_window_message(WIN32_WM_SETTINGCHANGE, 0),
        Some(AppearanceWindowMessageKind::SettingChange)
    );
    assert_eq!(
        classify_appearance_window_message(WIN32_WM_THEMECHANGED, 0),
        Some(AppearanceWindowMessageKind::ThemeChanged)
    );
    assert_eq!(
        classify_appearance_window_message(WIN32_WM_SYSCOLORCHANGE, 0),
        Some(AppearanceWindowMessageKind::SysColorChanged)
    );
    assert_eq!(
        classify_appearance_window_message(WIN32_WM_DWMCOLORIZATIONCOLORCHANGED, 0),
        Some(AppearanceWindowMessageKind::DwmColorizationChanged)
    );
    assert_eq!(
        classify_appearance_window_message(WIN32_WM_POWERBROADCAST, WIN32_PBT_POWERSETTINGCHANGE),
        Some(AppearanceWindowMessageKind::PowerSettingChanged)
    );
    assert_eq!(
        classify_appearance_window_message(WIN32_WM_POWERBROADCAST, 0x0004),
        None
    );

    assert!(is_relevant_setting_change_section(None));
    assert!(is_relevant_setting_change_section(Some(
        "ImmersiveColorSet"
    )));
    assert!(is_relevant_setting_change_section(Some("highcontrast")));
    assert!(!is_relevant_setting_change_section(Some("Environment")));

    assert_eq!(parse_power_saving_status_payload(&[1, 0, 0, 0]), Some(true));
    assert_eq!(
        parse_power_saving_status_payload(&[0, 0, 0, 0]),
        Some(false)
    );
    assert_eq!(parse_power_saving_status_payload(&[1]), Some(true));
    assert_eq!(parse_power_saving_status_payload(&[]), None);

    let initial = OsAppearanceState::default();
    let mut tracker = AppearanceTracker::new(initial);
    assert_eq!(
        tracker.update(initial, AppearanceChangeReason::ColorValuesChanged),
        None
    );

    let updated = OsAppearanceState {
        battery_saver: true,
        ..initial
    };
    let change = tracker
        .update(updated, AppearanceChangeReason::PowerSavingStatusChanged)
        .expect("distinct appearance state must emit change");
    assert_eq!(change.previous, initial);
    assert_eq!(change.current, updated);
    assert_eq!(
        change.reason,
        AppearanceChangeReason::PowerSavingStatusChanged
    );
    assert_eq!(tracker.current(), updated);

    assert_eq!(
        AppearanceChangeReason::from_wakeup_code(
            AppearanceChangeReason::PowerSavingStatusChanged.as_wakeup_code()
        ),
        AppearanceChangeReason::PowerSavingStatusChanged
    );
}

#[test]
fn p0_09_locale_tag_normalization_tray_menu_and_wm_app_constants() {
    use ijad_win32::{
        TrayMenuItem, WM_APP_APPEARANCE, WM_APP_QUIT, WM_APP_TRAY, WM_APP_WAKE,
        normalize_locale_tag,
    };

    // Custom WM_APP_* message IDs must be strictly distinct and >= WM_APP (0x8000).
    let msgs = [WM_APP_TRAY, WM_APP_APPEARANCE, WM_APP_WAKE, WM_APP_QUIT];
    for (i, &m) in msgs.iter().enumerate() {
        assert!(m >= 0x8000);
        for &other in &msgs[i + 1..] {
            assert_ne!(m, other, "duplicate WM_APP_* message constant");
        }
    }

    assert_eq!(normalize_locale_tag("id_ID"), Some("id-ID".to_owned()));
    assert_eq!(normalize_locale_tag("  en-US "), Some("en-US".to_owned()));
    assert_eq!(normalize_locale_tag(""), None);
    assert_eq!(normalize_locale_tag("en/US"), None);

    let items = vec![
        TrayMenuItem::action(1, "Open"),
        TrayMenuItem::Separator,
        TrayMenuItem::submenu(
            "Sub",
            vec![
                TrayMenuItem::checkable(2, "A", true),
                TrayMenuItem::checkable(3, "B", false),
            ],
        ),
    ];
    assert_eq!(TrayMenuItem::count_actions(&items), 3);
}
