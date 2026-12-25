//! Deterministic Tier 1 cross-platform tests for `ijad-win32` (`P0-06`).
//!
//! These tests run identically on Linux and Windows (`x64` & `ARM64`) to verify
//! all platform-independent logic: UTF-16 encoding/surrogate-safe truncation,
//! Win32 command-line quoting, FFI panic containment, SID/SDDL & mutex naming,
//! Named Pipe path validation, EDID/GDI monitor topology merging, packaging
//! detection, tray v4 event decoding, and global hotkey VK/MOD translation.

use std::path::Path;

use ijad_core::{DpiScale, HotkeyBinding, MonitorKey, RectPx, TopologyFingerprint, WindowId};
use ijad_ipc::IpcEndpointConfig;
use ijad_win32::{
    AutoStartState, DEFAULT_MAX_PIPE_INSTANCES, DEFAULT_PIPE_BUFFER_BYTES,
    DEFAULT_TRAY_CALLBACK_MESSAGE, DisplayTopologySnapshot, EdidTargetRecord, GdiMonitorRecord,
    HotkeyConflictInfo, NamedPipeConfig, PORTABLE_FLAG_FILE, PackagingKind,
    SINGLE_INSTANCE_MUTEX_PREFIX, TRAY_TOOLTIP_CAPACITY, TrayCallbackEvent, TrayCallbackKind,
    TrayIconConfig, WIN32_MOD_ALT, WIN32_MOD_CONTROL, WIN32_MOD_NOREPEAT, WIN32_MOD_SHIFT,
    WIN32_MOD_WIN, Win32Error, build_run_command_line, canonicalize_sid, catch_ffi_panic,
    classify_packaging, extract_command_line_executable, format_win32_command_line,
    from_wide_null_terminated, map_key_name_to_vk, merge_monitor_snapshots, mutex_name_for_sid,
    owner_only_sddl_for_sid, to_wide_null, translate_hotkey_binding, validate_mutex_name,
    validate_pipe_path, write_wide_truncating,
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
