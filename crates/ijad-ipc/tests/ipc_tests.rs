#![forbid(unsafe_code)]
//! Comprehensive deterministic Tier 1 unit & integration tests for `ijad-ipc`
//! (`P0-05`: protocol v1 JSON schema, 4-byte LE framing codec, SDDL endpoints,
//! 60 Hz preview throttling, and hexagonal client/server transports).

use std::io::Cursor;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::thread;
use std::time::Duration;

use ijad_core::{
    AccentSource, ColorMode, DockId, DockLayerMode, DpiScale, FakeClock, FlavourId,
    HighContrastPalette, ModuleKind, MonitorInfo, MonitorKey, MonitorTarget, OsAppearanceState,
    RectDip, RectPx, ResolvedColorMode, Rgba8, ScreenEdge, TopologyFingerprint, VirtualDesktopGuid,
    VirtualDesktopScope, WidgetId, ZoneId,
};
use ijad_ipc::{
    CRATE_VERSION, DEFAULT_PREVIEW_MIN_INTERVAL, DockSummary, FRAME_HEADER_LEN,
    FlavourPreviewOverrides, FrameCodec, FrameDecoder, HotkeyConflict, IPC_PROTOCOL_VERSION,
    InMemoryIpcConnection, InMemoryIpcServer, InstalledFlavourSummary, InstalledWidgetSummary,
    IpcClient, IpcCommand, IpcConnection, IpcEndpointConfig, IpcEnvelope, IpcError, IpcEvent,
    IpcHandler, IpcMessage, IpcMessageKind, IpcResult, IpcServer, LuauErrorCard, LuauErrorKind,
    MAX_FRAME_PAYLOAD_BYTES, MAX_IPC_PATH_BYTES, ModuleStatus, PreviewPatch, PreviewPatchThrottler,
    StateSnapshot, WidgetRuntimeKind, decode_envelope, decode_frame, encode_envelope, encode_frame,
    parse_sid_from_pipe_name, pipe_name_for_sid, pipe_sddl_for_sid, read_envelope_opt,
    read_frame_opt, serve_connection, validate_windows_sid, write_envelope, write_frame,
};

fn sample_monitor(device_path: &str, name: &str, primary: bool, dpi: u32) -> MonitorInfo {
    let key = match MonitorKey::new(device_path) {
        Ok(k) => k,
        Err(err) => panic!("sample_monitor received invalid monitor key `{device_path}`: {err}"),
    };
    MonitorInfo {
        key,
        friendly_name: name.to_owned(),
        is_primary: primary,
        bounds_px: RectPx::new(0, 0, 2560, 1440),
        work_area_px: RectPx::new(0, 0, 2560, 1392),
        dpi: DpiScale::from_dpi(dpi),
    }
}

fn sample_snapshot() -> StateSnapshot {
    let primary = sample_monitor(
        r"\\?\DISPLAY#GSM5B9F#5&12345678&0&UID4352#{e6f07b5f-ee97-4a90-b076-33f57bf4eaa7}",
        "LG UltraFine 27",
        true,
        144,
    );
    let secondary = sample_monitor(
        r"\\?\DISPLAY#DELA123#5&87654321&0&UID4353#{e6f07b5f-ee97-4a90-b076-33f57bf4eaa7}",
        "Dell U2424H",
        false,
        96,
    );
    let monitors = vec![primary.clone(), secondary];
    let topology_fingerprint = TopologyFingerprint::from_monitors(&monitors);

    StateSnapshot {
        core_version: CRATE_VERSION.to_owned(),
        active_flavour: FlavourId::glass(),
        topology_fingerprint,
        monitors,
        modules: vec![
            ModuleStatus {
                module: ModuleKind::Dock,
                enabled: true,
                running: true,
                paused_for_fullscreen: false,
                estimated_ram_bytes: 12 * 1024 * 1024,
            },
            ModuleStatus {
                module: ModuleKind::Zones,
                enabled: false,
                running: false,
                paused_for_fullscreen: false,
                estimated_ram_bytes: 0,
            },
            ModuleStatus {
                module: ModuleKind::Widgets,
                enabled: true,
                running: true,
                paused_for_fullscreen: true,
                estimated_ram_bytes: 18 * 1024 * 1024,
            },
        ],
        core_private_working_set_bytes: 7 * 1024 * 1024,
        os_appearance: OsAppearanceState {
            color_mode: ResolvedColorMode::Dark,
            accent_color: Rgba8::rgb(0x4D, 0xA3, 0xFF),
            high_contrast: false,
            high_contrast_palette: Some(HighContrastPalette::default()),
            reduced_motion: false,
            transparency_enabled: true,
            battery_saver: false,
        },
        docks: vec![DockSummary {
            dock_id: DockId("main-dock".to_owned()),
            label: "Primary Dock".to_owned(),
            monitor_key: Some(primary.key),
            edge: ScreenEdge::Bottom,
            layer: DockLayerMode::Intellihide,
        }],
        hotkey_conflicts: vec![HotkeyConflict {
            action: "toggle_dock".to_owned(),
            binding: "Win+Alt+D".to_owned(),
            reason: "already registered by another application".to_owned(),
        }],
        installed_flavours: vec![
            InstalledFlavourSummary {
                id: FlavourId::fluent(),
                name: "Fluent".to_owned(),
                builtin: true,
                author: Some("ItsJustADock Contributors".to_owned()),
            },
            InstalledFlavourSummary {
                id: FlavourId::glass(),
                name: "Glass".to_owned(),
                builtin: true,
                author: Some("ItsJustADock Contributors".to_owned()),
            },
        ],
        installed_widgets: vec![
            InstalledWidgetSummary {
                id: WidgetId("clock-main".to_owned()),
                name: "Clock & Date".to_owned(),
                kind: WidgetRuntimeKind::Builtin,
                enabled: true,
                network_opt_in: false,
            },
            InstalledWidgetSummary {
                id: WidgetId("custom-meter".to_owned()),
                name: "System Meter".to_owned(),
                kind: WidgetRuntimeKind::Luau,
                enabled: true,
                network_opt_in: false,
            },
        ],
        luau_errors: vec![LuauErrorCard {
            widget_id: WidgetId("broken-script".to_owned()),
            widget_name: "Broken Script".to_owned(),
            error_kind: LuauErrorKind::Timeout,
            line: Some(14),
            message: "script exceeded 5 ms watchdog budget".to_owned(),
        }],
        debug_overlay_enabled: true,
        preview_active: false,
    }
}

#[test]
fn technical_design_golden_preview_patch_json_matches_verbatim() {
    // Exact JSON example from docs/TECHNICAL_DESIGN.md Section 8.
    let spec_json = r#"{
      "protocol_version": 1,
      "id": 42,
      "kind": "preview_patch",
      "payload": {
        "target": "flavour",
        "active_flavour": "glass",
        "overrides": { "blur_radius": 24.0, "auto_defloat": true }
      }
    }"#;

    let decoded = IpcEnvelope::from_json_str(spec_json).expect("spec JSON must parse cleanly");
    assert_eq!(decoded.protocol_version, IPC_PROTOCOL_VERSION);
    assert_eq!(decoded.id, 42);
    assert_eq!(decoded.kind(), IpcMessageKind::PreviewPatch);

    let expected = IpcEnvelope::preview_patch(
        42,
        PreviewPatch::Flavour {
            active_flavour: Some(FlavourId::glass()),
            scope: None,
            dock_id: None,
            overrides: FlavourPreviewOverrides {
                blur_radius: Some(24.0),
                auto_defloat: Some(true),
                ..FlavourPreviewOverrides::default()
            },
        },
    );
    assert_eq!(decoded, expected);

    // Re-serialize and verify exact top-level and nested JSON structure without stray null fields.
    let encoded_value: serde_json::Value =
        serde_json::from_str(&decoded.to_json_string().expect("serialize")).expect("valid JSON");
    let spec_value: serde_json::Value = serde_json::from_str(spec_json).expect("valid spec JSON");
    assert_eq!(encoded_value, spec_value);
}

#[test]
fn all_four_message_categories_round_trip_through_4byte_framed_codec() {
    let vd_guid = VirtualDesktopGuid::parse("12345678-1234-5678-9abc-def012345678").expect("guid");
    let monitor = sample_monitor(r"\\?\DISPLAY#TEST#1", "Primary Display", true, 120);
    let topo = TopologyFingerprint::from_monitors(std::slice::from_ref(&monitor));

    let envelopes = vec![
        // 1. Commands (all variants)
        IpcEnvelope::command(
            1,
            IpcCommand::SetModuleEnabled {
                module: ModuleKind::Dock,
                enabled: true,
            },
        ),
        IpcEnvelope::command(
            2,
            IpcCommand::SetActiveFlavour {
                flavour_id: FlavourId::breeze(),
            },
        ),
        IpcEnvelope::command(
            3,
            IpcCommand::PinToDock {
                dock_id: Some(DockId("main-dock".to_owned())),
                path: r"C:\Program Files\PowerShell\7\pwsh.exe".to_owned(),
            },
        ),
        IpcEnvelope::command(
            4,
            IpcCommand::PinToDock {
                dock_id: None,
                path: "Microsoft.WindowsTerminal_8wekyb3d8bbwe!App".to_owned(),
            },
        ),
        IpcEnvelope::command(
            5,
            IpcCommand::CreateFolderPortal {
                path: r"C:\Users\Dev\Projects".to_owned(),
                title: Some("Projects".to_owned()),
            },
        ),
        IpcEnvelope::command(6, IpcCommand::QuickHideZones { hidden: None }),
        IpcEnvelope::command(7, IpcCommand::QuickHideZones { hidden: Some(true) }),
        IpcEnvelope::command(8, IpcCommand::ReloadConfig),
        IpcEnvelope::command(
            9,
            IpcCommand::FocusSettings {
                page: Some("appearance".to_owned()),
            },
        ),
        IpcEnvelope::command(10, IpcCommand::RequestStateSnapshot),
        IpcEnvelope::command(11, IpcCommand::RevertPreview),
        IpcEnvelope::command(
            12,
            IpcCommand::ToggleDebugOverlay {
                enabled: Some(true),
            },
        ),
        IpcEnvelope::command(13, IpcCommand::Shutdown),
        // 2. PreviewPatch (all 4 targets)
        IpcEnvelope::preview_patch(
            14,
            PreviewPatch::Flavour {
                active_flavour: Some(FlavourId::adwaita()),
                scope: Some(ModuleKind::Dock),
                dock_id: Some(DockId("secondary-dock".to_owned())),
                overrides: FlavourPreviewOverrides {
                    color_mode: Some(ColorMode::Dark),
                    accent_source: Some(AccentSource::Custom(Rgba8::rgb(0x35, 0x84, 0xE4))),
                    blur_radius: Some(0.0),
                    saturation: Some(1.0),
                    luminosity_blend: Some(false),
                    specular_rim: Some(false),
                    noise_opacity: Some(0.0),
                    auto_defloat: Some(true),
                    corner_smoothing: Some(0.6),
                    corner_radius_sm: Some(6.0),
                    corner_radius_md: Some(12.0),
                    corner_radius_lg: Some(18.0),
                    dock_floating_gap: Some(8.0),
                    ui_font: Some("Inter Variable".to_owned()),
                    mono_font: Some("JetBrains Mono Variable".to_owned()),
                    base_font_size: Some(14.0),
                    icon_set: Some("lucide".to_owned()),
                    icon_stroke_width: Some(1.5),
                    indicator_style: Some("pill".to_owned()),
                    tooltip_style: Some("pill".to_owned()),
                    magnification_enabled: Some(true),
                    magnification_scale: Some(1.55),
                    eco_on_battery_saver: Some(true),
                },
            },
        ),
        IpcEnvelope::preview_patch(
            15,
            PreviewPatch::DockLayout {
                dock_id: DockId("main-dock".to_owned()),
                monitor_target: Some(MonitorTarget::Edid(monitor.key.clone())),
                edge: Some(ScreenEdge::Left),
                layer: Some(DockLayerMode::AppBar),
                icon_size_dip: Some(48.0),
                floating_gap_dip: Some(10.0),
                magnification_scale: Some(1.4),
                auto_defloat: Some(true),
            },
        ),
        IpcEnvelope::preview_patch(
            16,
            PreviewPatch::ZoneLayout {
                zone_id: ZoneId("projects-zone".to_owned()),
                bounds_dip: Some(RectDip::new(32.0, 48.0, 360.0, 280.0)),
                opacity: Some(0.85),
                rolled_up: Some(false),
                virtual_desktops: Some(VirtualDesktopScope::Pinned(vec![vd_guid])),
            },
        ),
        IpcEnvelope::preview_patch(
            17,
            PreviewPatch::WidgetLayout {
                widget_id: WidgetId("clock-main".to_owned()),
                bounds_dip: Some(RectDip::new(1200.0, 40.0, 260.0, 140.0)),
                opacity: Some(0.95),
                click_through: Some(true),
                virtual_desktops: Some(VirtualDesktopScope::All),
            },
        ),
        // 3. StateSnapshot
        IpcEnvelope::state_snapshot(18, sample_snapshot()),
        // 4. Events (all 8 variants)
        IpcEnvelope::event(
            19,
            IpcEvent::MonitorsChanged {
                topology_fingerprint: topo,
                monitors: vec![monitor],
            },
        ),
        IpcEnvelope::event(
            20,
            IpcEvent::FlavourApplied {
                flavour_id: FlavourId::glass(),
                preview: false,
                swap_duration_ms: Some(42),
            },
        ),
        IpcEnvelope::event(
            21,
            IpcEvent::ConfigError {
                file: "docks.toml".to_owned(),
                line: Some(19),
                column: Some(7),
                msg: "expected string, found integer".to_owned(),
            },
        ),
        IpcEnvelope::event(
            22,
            IpcEvent::HotkeyConflict {
                action: "quick_hide_zones".to_owned(),
                binding: "Win+Alt+Z".to_owned(),
                reason: "already in use".to_owned(),
            },
        ),
        IpcEnvelope::event(
            23,
            IpcEvent::ModuleStateChanged {
                module: ModuleKind::Widgets,
                enabled: true,
                running: true,
                paused_for_fullscreen: true,
            },
        ),
        IpcEnvelope::event(
            24,
            IpcEvent::LuauWidgetError {
                card: LuauErrorCard {
                    widget_id: WidgetId("weather-luau".to_owned()),
                    widget_name: "Custom Weather".to_owned(),
                    error_kind: LuauErrorKind::PermissionDenied,
                    line: Some(8),
                    message: "domain `evil.example` not in allowed_domains".to_owned(),
                },
            },
        ),
        IpcEnvelope::event(
            25,
            IpcEvent::PreviewReverted {
                reason: "settings pipe disconnected".to_owned(),
            },
        ),
        IpcEnvelope::event(
            26,
            IpcEvent::CommandAck {
                request_id: 3,
                ok: true,
                error: None,
            },
        ),
    ];

    // Verify single-frame slice encode/decode and stream write/read round-trips.
    let mut wire_stream = Vec::new();
    for env in &envelopes {
        let framed = encode_envelope(env).expect("encode envelope");
        let declared_len = u32::from_le_bytes([framed[0], framed[1], framed[2], framed[3]]);
        assert_eq!(declared_len as usize, framed.len() - FRAME_HEADER_LEN);

        let decoded = decode_envelope(&framed).expect("decode envelope");
        assert_eq!(&decoded, env);

        write_envelope(&mut wire_stream, env).expect("write envelope");
    }

    let mut cursor = Cursor::new(wire_stream);
    let mut read_back = Vec::new();
    while let Some(env) = read_envelope_opt(&mut cursor).expect("read stream") {
        read_back.push(env);
    }
    assert_eq!(read_back, envelopes);
}

#[test]
fn set_active_flavour_accepts_id_alias() {
    let raw = r#"{
        "protocol_version": 1,
        "id": 9,
        "kind": "command",
        "payload": { "action": "set_active_flavour", "id": "fluent" }
    }"#;
    let decoded = IpcEnvelope::from_json_str(raw).expect("id alias accepted");
    assert_eq!(
        decoded,
        IpcEnvelope::command(
            9,
            IpcCommand::SetActiveFlavour {
                flavour_id: FlavourId::fluent(),
            }
        )
    );
}

#[test]
fn framing_codec_enforces_little_endian_length_and_1mib_cap() {
    // Verify explicit little-endian byte order for 258 bytes (0x0000_0102 -> [0x02, 0x01, 0x00, 0x00]).
    let payload_258 = vec![b'a'; 258];
    let framed_258 = encode_frame(&payload_258).expect("encode 258 bytes");
    assert_eq!(&framed_258[..4], &[0x02, 0x01, 0x00, 0x00]);
    assert_eq!(
        decode_frame(&framed_258).expect("decode 258 bytes"),
        payload_258.as_slice()
    );

    // Exact 1 MiB ceiling succeeds.
    let exact_max = vec![b'x'; MAX_FRAME_PAYLOAD_BYTES];
    let framed_max = encode_frame(&exact_max).expect("exact 1 MiB must succeed");
    assert_eq!(
        decode_frame(&framed_max).expect("decode exact 1 MiB").len(),
        MAX_FRAME_PAYLOAD_BYTES
    );

    // 1 MiB + 1 byte is rejected on encode.
    let oversized = vec![b'x'; MAX_FRAME_PAYLOAD_BYTES + 1];
    let err = encode_frame(&oversized).expect_err("oversized encode rejected");
    assert!(matches!(
        err,
        IpcError::FrameTooLarge {
            actual_bytes,
            max_bytes,
        } if actual_bytes == MAX_FRAME_PAYLOAD_BYTES + 1 && max_bytes == MAX_FRAME_PAYLOAD_BYTES
    ));

    // Hostile 4 GiB header (0xFFFF_FFFF) is rejected BEFORE allocating memory!
    let hostile_header = u32::MAX.to_le_bytes();
    assert!(matches!(
        decode_frame(&hostile_header),
        Err(IpcError::FrameTooLarge {
            actual_bytes,
            max_bytes: MAX_FRAME_PAYLOAD_BYTES,
        }) if actual_bytes == u32::MAX as usize
    ));

    let mut hostile_cursor = Cursor::new(hostile_header.to_vec());
    assert!(matches!(
        read_frame_opt(&mut hostile_cursor),
        Err(IpcError::FrameTooLarge {
            actual_bytes,
            max_bytes: MAX_FRAME_PAYLOAD_BYTES,
        }) if actual_bytes == u32::MAX as usize
    ));

    // Custom codec cap validation.
    assert!(FrameCodec::with_max_payload_bytes(0).is_err());
    assert!(FrameCodec::with_max_payload_bytes(MAX_FRAME_PAYLOAD_BYTES + 1).is_err());
    let small_codec = FrameCodec::with_max_payload_bytes(64).expect("custom 64B cap");
    assert!(matches!(
        small_codec.encode_frame(&[b'z'; 65]),
        Err(IpcError::FrameTooLarge {
            actual_bytes: 65,
            max_bytes: 64
        })
    ));
}

#[test]
fn framing_codec_rejects_empty_truncated_and_trailing_frames() {
    // Empty payload on encode and zero-length header on decode/stream.
    assert!(matches!(encode_frame(&[]), Err(IpcError::EmptyFrame)));
    assert!(matches!(
        decode_frame(&0u32.to_le_bytes()),
        Err(IpcError::EmptyFrame)
    ));
    let mut zero_cursor = Cursor::new(0u32.to_le_bytes().to_vec());
    assert!(matches!(
        read_frame_opt(&mut zero_cursor),
        Err(IpcError::EmptyFrame)
    ));

    // Clean EOF at boundary returns Ok(None).
    let mut empty_stream = Cursor::new(Vec::<u8>::new());
    assert_eq!(read_frame_opt(&mut empty_stream).expect("clean EOF"), None);

    // Partial header (1..=3 bytes) -> TruncatedFrame.
    assert!(matches!(
        decode_frame(&[0x05, 0x00]),
        Err(IpcError::TruncatedFrame {
            expected_bytes: 4,
            actual_bytes: 2
        })
    ));
    let mut partial_header = Cursor::new(vec![0x05, 0x00, 0x00]);
    assert!(matches!(
        read_frame_opt(&mut partial_header),
        Err(IpcError::TruncatedFrame {
            expected_bytes: 4,
            actual_bytes: 3
        })
    ));

    // Truncated payload -> TruncatedFrame.
    let mut truncated_body = Vec::new();
    truncated_body.extend_from_slice(&10u32.to_le_bytes());
    truncated_body.extend_from_slice(b"1234");
    assert!(matches!(
        decode_frame(&truncated_body),
        Err(IpcError::TruncatedFrame {
            expected_bytes: 10,
            actual_bytes: 4
        })
    ));
    let mut truncated_cursor = Cursor::new(truncated_body);
    assert!(matches!(
        read_frame_opt(&mut truncated_cursor),
        Err(IpcError::TruncatedFrame {
            expected_bytes: 10,
            actual_bytes: 4
        })
    ));

    // Trailing bytes on single-frame slice decode -> TrailingBytes.
    let mut with_trailing = encode_frame(b"hello").expect("encode");
    with_trailing.extend_from_slice(b"EXTRA");
    assert!(matches!(
        decode_frame(&with_trailing),
        Err(IpcError::TrailingBytes { trailing_bytes: 5 })
    ));
}

#[test]
fn streaming_frame_decoder_handles_trickle_coalesced_and_hostile_streams() {
    let e1 = IpcEnvelope::command(1, IpcCommand::ReloadConfig);
    let e2 = IpcEnvelope::command(2, IpcCommand::Shutdown);
    let e3 = IpcEnvelope::event(
        3,
        IpcEvent::CommandAck {
            request_id: 1,
            ok: true,
            error: None,
        },
    );

    let mut combined = Vec::new();
    write_frame(&mut combined, &e1.to_json_bytes().expect("json 1")).expect("f1");
    write_frame(&mut combined, &e2.to_json_bytes().expect("json 2")).expect("f2");
    write_frame(&mut combined, &e3.to_json_bytes().expect("json 3")).expect("f3");

    // 1. Byte-by-byte trickle feeding.
    let mut decoder = FrameDecoder::new();
    let mut decoded = Vec::new();
    for byte in &combined {
        decoder.push(std::slice::from_ref(byte)).expect("push byte");
        while let Some(env) = decoder.next_envelope().expect("decode trickle") {
            decoded.push(env);
        }
    }
    assert_eq!(decoded, vec![e1.clone(), e2.clone(), e3.clone()]);
    assert!(decoder.is_empty());

    // 2. Coalesced multi-frame push.
    decoder.push(&combined).expect("push coalesced");
    assert_eq!(decoder.next_envelope().expect("e1"), Some(e1));
    assert_eq!(decoder.next_envelope().expect("e2"), Some(e2));
    assert_eq!(decoder.next_envelope().expect("e3"), Some(e3));
    assert_eq!(decoder.next_envelope().expect("empty"), None);

    // 3. Immediate header rejection (oversized 4-byte header without waiting for body).
    decoder
        .push(&(MAX_FRAME_PAYLOAD_BYTES as u32 + 1).to_le_bytes())
        .expect("push header");
    assert!(matches!(
        decoder.next_frame(),
        Err(IpcError::FrameTooLarge { .. })
    ));
    decoder.clear();
    assert!(decoder.is_empty());

    // 4. Buffer overflow cap enforcement.
    let small = FrameCodec::with_max_payload_bytes(32).expect("32B codec");
    let mut bounded = FrameDecoder::with_codec(small)
        .with_max_buffered_bytes(64)
        .expect("64B buffer cap");
    assert!(matches!(
        bounded.push(&[0u8; 65]),
        Err(IpcError::BufferOverflow {
            buffered_bytes: 65,
            max_bytes: 64
        })
    ));
}

#[test]
fn malformed_json_invalid_utf8_and_unsupported_protocol_version_are_rejected() {
    // 1. Invalid UTF-8 bytes inside a valid length-prefixed frame.
    let bad_utf8_frame = encode_frame(&[0xFF, 0xFE, 0xFD]).expect("frame raw bytes");
    assert!(matches!(
        decode_envelope(&bad_utf8_frame),
        Err(IpcError::InvalidUtf8(_))
    ));

    // 2. Malformed JSON payloads.
    for bad_json in [
        "{not valid json",
        "[1, 2, 3]",
        "{}",
        r#"{"protocol_version":1,"id":1,"kind":"unknown_kind","payload":{}}"#,
        r#"{"protocol_version":1,"id":"not-a-u64","kind":"command","payload":{"action":"shutdown"}}"#,
        r#"{"protocol_version":1,"id":1,"kind":"command","payload":{"action":"set_module_enabled","module":"unknown","enabled":true}}"#,
    ] {
        let framed = encode_frame(bad_json.as_bytes()).expect("frame bad json");
        assert!(
            matches!(decode_envelope(&framed), Err(IpcError::InvalidJson { .. })),
            "expected InvalidJson for `{bad_json}`"
        );
    }

    // 3. Unsupported protocol_version with known v1 kind (v0 and v2).
    for version in [0u32, 2u32] {
        let json = format!(
            r#"{{"protocol_version":{version},"id":1,"kind":"command","payload":{{"action":"shutdown"}}}}"#
        );
        let framed = encode_frame(json.as_bytes()).expect("frame bad version");
        assert!(matches!(
            decode_envelope(&framed),
            Err(IpcError::UnsupportedProtocolVersion { found, expected: 1 }) if found == version
        ));
    }

    // 4. Future protocol_version with an unrecognized future `kind` still yields UnsupportedProtocolVersion!
    let future_v99 = r#"{"protocol_version":99,"id":7,"kind":"quantum_sync","payload":{"x":1}}"#;
    assert!(matches!(
        IpcEnvelope::from_json_str(future_v99),
        Err(IpcError::UnsupportedProtocolVersion {
            found: 99,
            expected: 1
        })
    ));
}

#[test]
fn semantic_validation_blocks_hostile_paths_invalid_slugs_and_non_finite_floats() {
    // Empty path, NUL path, and oversized path in PinToDock / CreateFolderPortal.
    for cmd in [
        IpcCommand::PinToDock {
            dock_id: None,
            path: "   ".to_owned(),
        },
        IpcCommand::PinToDock {
            dock_id: Some(DockId(String::new())),
            path: r"C:\app.exe".to_owned(),
        },
        IpcCommand::PinToDock {
            dock_id: None,
            path: "C:\\bad\0path.exe".to_owned(),
        },
        IpcCommand::CreateFolderPortal {
            path: "a".repeat(MAX_IPC_PATH_BYTES + 1),
            title: None,
        },
        IpcCommand::CreateFolderPortal {
            path: r"C:\Work".to_owned(),
            title: Some("   ".to_owned()),
        },
    ] {
        assert!(
            matches!(
                IpcEnvelope::command(1, cmd).to_json_bytes(),
                Err(IpcError::Validation { .. })
            ),
            "invalid command must fail validation"
        );
    }

    // Path-traversal / malformed FlavourId injected over raw JSON.
    let hostile_flavour_cmd = r#"{
        "protocol_version": 1,
        "id": 10,
        "kind": "command",
        "payload": { "action": "set_active_flavour", "flavour_id": "../../etc/passwd" }
    }"#;
    assert!(matches!(
        IpcEnvelope::from_json_str(hostile_flavour_cmd),
        Err(IpcError::Validation {
            field: "payload.flavour_id",
            ..
        })
    ));

    let hostile_flavour_preview = r#"{
        "protocol_version": 1,
        "id": 11,
        "kind": "preview_patch",
        "payload": { "target": "flavour", "active_flavour": "Bad Flavour!" }
    }"#;
    assert!(matches!(
        IpcEnvelope::from_json_str(hostile_flavour_preview),
        Err(IpcError::Validation {
            field: "payload.active_flavour",
            ..
        })
    ));

    // Non-finite floats & out-of-range opacity in PreviewPatch.
    let nan_patch = IpcEnvelope::preview_patch(
        12,
        PreviewPatch::Flavour {
            active_flavour: None,
            scope: None,
            dock_id: None,
            overrides: FlavourPreviewOverrides {
                blur_radius: Some(f32::NAN),
                ..FlavourPreviewOverrides::default()
            },
        },
    );
    assert!(matches!(
        nan_patch.to_json_bytes(),
        Err(IpcError::Validation {
            field: "payload.overrides.blur_radius",
            ..
        })
    ));

    let bad_opacity_patch = IpcEnvelope::preview_patch(
        13,
        PreviewPatch::ZoneLayout {
            zone_id: ZoneId("z1".to_owned()),
            bounds_dip: None,
            opacity: Some(1.5),
            rolled_up: None,
            virtual_desktops: None,
        },
    );
    assert!(matches!(
        bad_opacity_patch.to_json_bytes(),
        Err(IpcError::Validation {
            field: "payload.opacity",
            ..
        })
    ));

    // Empty ConfigError fields rejected.
    let empty_err_event = IpcEnvelope::event(
        14,
        IpcEvent::ConfigError {
            file: String::new(),
            line: Some(1),
            column: None,
            msg: "syntax error".to_owned(),
        },
    );
    assert!(matches!(
        empty_err_event.to_json_bytes(),
        Err(IpcError::Validation {
            field: "payload.file",
            ..
        })
    ));
}

#[test]
fn endpoint_and_sddl_builder_validates_windows_sids_strictly() {
    let sid = "S-1-5-21-3623811015-3361044348-30300820-1013";
    let cfg = IpcEndpointConfig::for_user_sid(sid).expect("valid SID");
    assert_eq!(cfg.user_sid(), sid);
    assert_eq!(
        cfg.pipe_name(),
        r"\\.\pipe\itsjustadock-S-1-5-21-3623811015-3361044348-30300820-1013-v1"
    );
    assert_eq!(
        cfg.sddl(),
        "D:(A;;GA;;;OW)(A;;GA;;;S-1-5-21-3623811015-3361044348-30300820-1013)"
    );
    assert_eq!(pipe_name_for_sid(sid).expect("pipe_name"), cfg.pipe_name());
    assert_eq!(pipe_sddl_for_sid(sid).expect("sddl"), cfg.sddl());
    assert_eq!(
        parse_sid_from_pipe_name(cfg.pipe_name()).expect("parse sid"),
        sid
    );

    // Reject SDDL injection, path traversal, wrong revision, empty, and overflowed sub-authorities.
    for bad_sid in [
        "",
        "   ",
        "S-2-5-21-1000",
        "S-1-5",
        "S-1-5-21-1000)(A;;GA;;;WD",
        r"S-1-5-21-1000\..\evil",
        "S-1-5-21-99999999999999",
        "S-1-5-1-2-3-4-5-6-7-8-9-10-11-12-13-14-15-16",
        "S-1-5-21-1000\0",
        "not-a-sid",
    ] {
        assert!(
            validate_windows_sid(bad_sid).is_err(),
            "bad SID `{bad_sid}` must be rejected"
        );
        assert!(IpcEndpointConfig::for_user_sid(bad_sid).is_err());
    }

    // Reject spoofed pipe names.
    for bad_pipe in [
        r"\\.\pipe\otherapp-S-1-5-21-1000-v1",
        r"\\.\pipe\itsjustadock-S-1-5-21-1000-v2",
        r"\\.\pipe\itsjustadock-s-1-5-21-1000-v1",
        r"\\.\pipe\itsjustadock-..\pipe\evil-v1",
    ] {
        assert!(
            parse_sid_from_pipe_name(bad_pipe).is_err(),
            "bad pipe `{bad_pipe}` must be rejected"
        );
    }
}

#[test]
fn preview_patch_throttler_caps_at_60hz_and_coalesces_latest_value() {
    let clock = FakeClock::unix_epoch();
    let mut throttler = PreviewPatchThrottler::new();
    assert_eq!(throttler.min_interval(), DEFAULT_PREVIEW_MIN_INTERVAL);

    let make_patch = |blur: f32| PreviewPatch::Flavour {
        active_flavour: Some(FlavourId::glass()),
        scope: None,
        dock_id: None,
        overrides: FlavourPreviewOverrides {
            blur_radius: Some(blur),
            ..FlavourPreviewOverrides::default()
        },
    };

    // First submit at t=0 emits immediately.
    assert_eq!(
        throttler.submit(make_patch(10.0), &clock),
        Some(make_patch(10.0))
    );
    assert!(!throttler.has_pending());

    // Rapid slider updates within 16.67 ms coalesce to latest (22.0), dropping 12.0 and 18.0.
    clock.advance(Duration::from_millis(4));
    assert_eq!(throttler.submit(make_patch(12.0), &clock), None);
    clock.advance(Duration::from_millis(4));
    assert_eq!(throttler.submit(make_patch(18.0), &clock), None);
    clock.advance(Duration::from_millis(4));
    assert_eq!(throttler.submit(make_patch(22.0), &clock), None);
    assert!(throttler.has_pending());
    assert_eq!(throttler.poll_due(&clock), None);

    // Once >= 16.67 ms has elapsed since t=0, poll_due emits the latest coalesced patch (22.0).
    clock.advance(Duration::from_millis(5)); // total 17 ms
    assert_eq!(throttler.poll_due(&clock), Some(make_patch(22.0)));
    assert!(!throttler.has_pending());

    // Flush emits a trailing pending patch immediately on pointer release.
    clock.advance(Duration::from_millis(2));
    assert_eq!(throttler.submit(make_patch(28.0), &clock), None);
    assert_eq!(throttler.flush(&clock), Some(make_patch(28.0)));
    assert!(!throttler.has_pending());
}

struct MockCoreHandler {
    preview_reverted: Arc<AtomicBool>,
    preview_active: bool,
    messages_seen: Arc<AtomicUsize>,
}

impl IpcHandler for MockCoreHandler {
    fn handle_message(&mut self, envelope: IpcEnvelope) -> IpcResult<Vec<IpcEnvelope>> {
        self.messages_seen.fetch_add(1, Ordering::SeqCst);
        match envelope.message {
            IpcMessage::Command(IpcCommand::RequestStateSnapshot) => {
                Ok(vec![IpcEnvelope::state_snapshot(
                    envelope.id,
                    sample_snapshot(),
                )])
            }
            IpcMessage::Command(IpcCommand::PinToDock { .. }) => Ok(vec![IpcEnvelope::event(
                envelope.id,
                IpcEvent::CommandAck {
                    request_id: envelope.id,
                    ok: true,
                    error: None,
                },
            )]),
            IpcMessage::PreviewPatch(PreviewPatch::Flavour { active_flavour, .. }) => {
                self.preview_active = true;
                Ok(vec![IpcEnvelope::event(
                    envelope.id,
                    IpcEvent::FlavourApplied {
                        flavour_id: active_flavour.unwrap_or_else(FlavourId::fluent),
                        preview: true,
                        swap_duration_ms: Some(12),
                    },
                )])
            }
            _ => Ok(Vec::new()),
        }
    }

    fn on_disconnect(&mut self) {
        if self.preview_active {
            self.preview_active = false;
            self.preview_reverted.store(true, Ordering::SeqCst);
        }
    }
}

#[test]
fn in_memory_ipc_server_client_session_reverts_preview_on_disconnect() {
    let endpoint = pipe_name_for_sid("S-1-5-21-1000-2000-3000-1001").expect("valid endpoint");
    let mut server = InMemoryIpcServer::bind(endpoint.clone());
    assert_eq!(server.endpoint(), endpoint);
    let client = server.client();

    // Wrong endpoint rejected cleanly.
    assert!(matches!(
        client.connect(r"\\.\pipe\itsjustadock-S-1-5-21-9999-v1"),
        Err(IpcError::InvalidEndpoint { .. })
    ));

    let preview_reverted = Arc::new(AtomicBool::new(false));
    let messages_seen = Arc::new(AtomicUsize::new(0));
    let handler_reverted = Arc::clone(&preview_reverted);
    let handler_seen = Arc::clone(&messages_seen);

    let server_thread = thread::spawn(move || -> IpcResult<usize> {
        let mut conn = server.accept()?.ok_or(IpcError::ConnectionClosed)?;
        let mut handler = MockCoreHandler {
            preview_reverted: handler_reverted,
            preview_active: false,
            messages_seen: handler_seen,
        };
        let count = serve_connection(&mut conn, &mut handler)?;
        server.shutdown()?;
        Ok(count)
    });

    let mut conn = client
        .connect(&endpoint)
        .expect("connect to in-memory server");

    // 1. Request initial StateSnapshot.
    conn.send(&IpcEnvelope::command(1, IpcCommand::RequestStateSnapshot))
        .expect("send snapshot request");
    let snap_reply = conn
        .recv()
        .expect("recv snapshot")
        .expect("expected snapshot envelope");
    assert_eq!(snap_reply.kind(), IpcMessageKind::StateSnapshot);
    assert_eq!(snap_reply.id, 1);

    // 2. Stream a live PreviewPatch without committing.
    conn.send(&IpcEnvelope::preview_patch(
        2,
        PreviewPatch::Flavour {
            active_flavour: Some(FlavourId::glass()),
            scope: None,
            dock_id: None,
            overrides: FlavourPreviewOverrides {
                blur_radius: Some(24.0),
                auto_defloat: Some(true),
                ..FlavourPreviewOverrides::default()
            },
        },
    ))
    .expect("send preview patch");
    let applied = conn
        .recv()
        .expect("recv flavour applied")
        .expect("expected event");
    assert_eq!(
        applied,
        IpcEnvelope::event(
            2,
            IpcEvent::FlavourApplied {
                flavour_id: FlavourId::glass(),
                preview: true,
                swap_duration_ms: Some(12),
            }
        )
    );

    // 3. Send PinToDock command and confirm CommandAck.
    conn.send(&IpcEnvelope::command(
        3,
        IpcCommand::PinToDock {
            dock_id: Some(DockId("main-dock".to_owned())),
            path: r"C:\Windows\notepad.exe".to_owned(),
        },
    ))
    .expect("send pin");
    let ack = conn.recv().expect("recv ack").expect("expected ack");
    assert_eq!(
        ack,
        IpcEnvelope::event(
            3,
            IpcEvent::CommandAck {
                request_id: 3,
                ok: true,
                error: None,
            }
        )
    );

    // 4. Close Settings pipe cleanly without committing -> Core must revert preview!
    conn.close().expect("close client");
    drop(conn);

    let handled = server_thread
        .join()
        .expect("server thread panicked")
        .expect("server session succeeded");
    assert_eq!(handled, 3);
    assert_eq!(messages_seen.load(Ordering::SeqCst), 3);
    assert!(preview_reverted.load(Ordering::SeqCst));

    // Subsequent connect after server shutdown returns ConnectionClosed.
    assert!(matches!(
        client.connect(&endpoint),
        Err(IpcError::ConnectionClosed)
    ));
}

#[test]
fn serve_connection_invokes_on_disconnect_even_after_hostile_frame_error() {
    let (mut client_conn, mut server_conn) = InMemoryIpcConnection::pair();
    let preview_reverted = Arc::new(AtomicBool::new(false));
    let messages_seen = Arc::new(AtomicUsize::new(0));

    // Queue one valid PreviewPatch followed by a hostile 4 GiB frame header,
    // keeping `client_conn` alive while the server sends the reply to frame #1
    // and then reads the hostile header on frame #2.
    client_conn
        .send(&IpcEnvelope::preview_patch(
            1,
            PreviewPatch::Flavour {
                active_flavour: Some(FlavourId::glass()),
                scope: None,
                dock_id: None,
                overrides: FlavourPreviewOverrides::default(),
            },
        ))
        .expect("send valid preview");
    client_conn
        .write_raw_bytes(&u32::MAX.to_le_bytes())
        .expect("inject hostile header");

    let mut handler = MockCoreHandler {
        preview_reverted: Arc::clone(&preview_reverted),
        preview_active: false,
        messages_seen: Arc::clone(&messages_seen),
    };
    let err = serve_connection(&mut server_conn, &mut handler)
        .expect_err("hostile header must abort session");
    assert!(
        matches!(
            err,
            IpcError::FrameTooLarge {
                actual_bytes,
                max_bytes: MAX_FRAME_PAYLOAD_BYTES,
            } if actual_bytes == u32::MAX as usize
        ),
        "expected FrameTooLarge, got {err:?}"
    );
    assert_eq!(messages_seen.load(Ordering::SeqCst), 1);
    assert!(
        preview_reverted.load(Ordering::SeqCst),
        "on_disconnect must always revert preview even after protocol error"
    );

    // Server reply to message #1 was cleanly delivered before frame #2 failed.
    let first_reply = client_conn
        .recv()
        .expect("recv first reply")
        .expect("expected FlavourApplied");
    assert_eq!(first_reply.kind(), IpcMessageKind::Event);
}

#[test]
fn serve_connection_invokes_on_disconnect_when_reply_hits_broken_pipe() {
    let (mut client_conn, mut server_conn) = InMemoryIpcConnection::pair();
    let preview_reverted = Arc::new(AtomicBool::new(false));
    let messages_seen = Arc::new(AtomicUsize::new(0));

    client_conn
        .send(&IpcEnvelope::preview_patch(
            1,
            PreviewPatch::Flavour {
                active_flavour: Some(FlavourId::glass()),
                scope: None,
                dock_id: None,
                overrides: FlavourPreviewOverrides::default(),
            },
        ))
        .expect("send valid preview");
    // Drop client immediately before server writes back `FlavourApplied`.
    drop(client_conn);

    let mut handler = MockCoreHandler {
        preview_reverted: Arc::clone(&preview_reverted),
        preview_active: false,
        messages_seen: Arc::clone(&messages_seen),
    };
    let err = serve_connection(&mut server_conn, &mut handler)
        .expect_err("writing to closed peer must return ConnectionClosed");
    assert!(matches!(err, IpcError::ConnectionClosed));
    assert_eq!(messages_seen.load(Ordering::SeqCst), 1);
    assert!(preview_reverted.load(Ordering::SeqCst));
}
