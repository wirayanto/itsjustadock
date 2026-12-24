//! Comprehensive deterministic unit tests for `ijad-core` (`P0-02`).

use std::path::{Path, PathBuf};
use std::time::Duration;

use ijad_core::{
    Clock, ColorMode, CoreError, CoreResult, CubicBezier, DEFAULT_HTTP_TIMEOUT_MS,
    DEFAULT_MAX_HTTP_RESPONSE_BYTES, DeleteMode, DpiScale, EdgeInsetsDip, FakeClock,
    FileAttributes, FileEntry, FileOps, FlavourId, GenerationId, HotkeyBinding, HttpRequest,
    HttpResponse, HttpTransport, IconBitmap, IconProvider, IconQuery, IconTarget, LaunchRequest,
    MAX_DPI, MIN_DPI, MagnificationConfig, MagnificationCurve, MonitorInfo, MonitorKey,
    MonitorTarget, OsAppearanceState, PointDip, RectDip, RectPx, ResolvedColorMode, Rgba8,
    STANDARD_DPI, ScreenEdge, SensorSample, SensorSource, SensorTopic, SizeDip, SnapConfig,
    SnapGuideKind, SnapGuideOrientation, SpringConfig, SpringState, SystemClock,
    TopologyFingerprint, VirtualDesktopGuid, VirtualDesktopScope, WCAG_AA_NORMAL_TEXT, WcagLevel,
    WindowHost, WindowId, WindowRole, WindowSpec, WindowZOrder, best_contrasting_text,
    contrast_ratio, evaluate_wcag, item_scale, meets_wcag_aa_large, meets_wcag_aa_normal,
    meets_wcag_aaa_normal, relative_luminance, resolve_monitor, solve_dock_magnification,
    solve_magnetic_snap,
};
use jiff::Timestamp;

// ---------------------------------------------------------------------------
// Geometry & DPI tests
// ---------------------------------------------------------------------------

#[test]
fn dpi_scale_clamps_and_converts_round_trip() {
    assert_eq!(DpiScale::from_dpi(0).dpi(), STANDARD_DPI);
    assert_eq!(DpiScale::from_dpi(12).dpi(), MIN_DPI);
    assert_eq!(DpiScale::from_dpi(999).dpi(), MAX_DPI);

    let scale_150 = DpiScale::from_dpi(144);
    assert!((scale_150.scale_factor() - 1.5).abs() < 1.0e-6);
    assert_eq!(scale_150.dip_to_px(48.0), 72);
    assert!((scale_150.px_to_dip(72) - 48.0).abs() < 1.0e-5);
    assert_eq!(scale_150.dip_to_px(f32::NAN), 0);

    let rect_dip = RectDip::new(10.0, 20.0, 100.0, 50.0);
    let rect_px = scale_150.rect_dip_to_px(rect_dip);
    assert_eq!(rect_px, RectPx::new(15, 30, 165, 105));
    let round_trip = scale_150.rect_px_to_dip(rect_px);
    assert_eq!(round_trip, rect_dip);
}

#[test]
fn rect_dip_and_rect_px_operations_behave_deterministically() {
    let a = RectDip::new(0.0, 0.0, 100.0, 80.0);
    let b = RectDip::new(50.0, 40.0, 100.0, 80.0);
    assert!(a.intersects(b));
    assert_eq!(
        a.intersection(b),
        Some(RectDip::new(50.0, 40.0, 50.0, 40.0))
    );
    assert!(a.contains_point(PointDip::new(50.0, 40.0)));
    assert!(!a.contains_point(PointDip::new(101.0, 40.0)));

    let clamped = RectDip::new(-20.0, 150.0, 30.0, 20.0).clamp_within(a);
    assert_eq!(clamped, RectDip::new(0.0, 60.0, 30.0, 20.0));

    let inset = a.inset(10.0);
    assert_eq!(inset, RectDip::new(10.0, 10.0, 80.0, 60.0));

    // Negative and NaN dimensions sanitize safely to 0.
    let bad_size = SizeDip::new(-5.0, f32::NAN);
    assert_eq!(
        bad_size,
        SizeDip {
            width: 0.0,
            height: 0.0
        }
    );
    let _insets = EdgeInsetsDip::symmetric(8.0, 4.0);

    // Borderless fullscreen coverage check with 1 px tolerance.
    let monitor = RectPx::from_xywh(0, 0, 1920, 1080);
    let borderless_game = RectPx::new(0, 0, 1920, 1080);
    let slightly_inset = RectPx::new(1, 1, 1919, 1079);
    let windowed = RectPx::new(100, 100, 1200, 800);
    assert!(borderless_game.approx_covers(monitor, 0));
    assert!(slightly_inset.approx_covers(monitor, 2));
    assert!(!windowed.approx_covers(monitor, 2));

    assert!(ScreenEdge::Top.is_horizontal());
    assert!(ScreenEdge::Left.is_vertical());
    assert_eq!(ScreenEdge::Bottom.opposite(), ScreenEdge::Top);
    assert_eq!(ScreenEdge::Right.opposite(), ScreenEdge::Left);
}

// ---------------------------------------------------------------------------
// Color & WCAG 2.1 luminance/contrast tests
// ---------------------------------------------------------------------------

#[test]
fn rgba8_hex_parsing_formatting_and_blending() {
    assert_eq!(Rgba8::from_hex("#FFF").unwrap(), Rgba8::WHITE);
    assert_eq!(Rgba8::from_hex("#0000").unwrap(), Rgba8::TRANSPARENT);
    assert_eq!(
        Rgba8::from_hex("#1A1C222E").unwrap(),
        Rgba8::rgba(0x1A, 0x1C, 0x22, 0x2E)
    );
    assert_eq!(
        Rgba8::from_hex("3584e4").unwrap(),
        Rgba8::rgb(0x35, 0x84, 0xE4)
    );
    assert_eq!(Rgba8::rgb(0x35, 0x84, 0xE4).to_hex_rgb(), "#3584E4");
    assert_eq!(
        Rgba8::rgba(0x1A, 0x1C, 0x22, 0x2E).to_hex_rgba(),
        "#1A1C222E"
    );

    assert!(Rgba8::from_hex("#12345").is_err());
    assert!(Rgba8::from_hex("#GGGGGG").is_err());

    // Source-over alpha compositing.
    let half_white = Rgba8::rgba(255, 255, 255, 128);
    let blended = half_white.blend_over(Rgba8::BLACK);
    assert_eq!(blended.a, 255);
    assert!((i16::from(blended.r) - 128).abs() <= 1);
}

#[test]
fn wcag_luminance_and_contrast_match_w3c_reference_values() {
    assert!((relative_luminance(Rgba8::BLACK) - 0.0).abs() < 1.0e-12);
    assert!((relative_luminance(Rgba8::WHITE) - 1.0).abs() < 1.0e-12);

    let max_cr = contrast_ratio(Rgba8::WHITE, Rgba8::BLACK);
    assert!((max_cr - 21.0).abs() < 1.0e-9);
    assert_eq!(
        evaluate_wcag(Rgba8::WHITE, Rgba8::BLACK),
        WcagLevel::AaaNormal
    );
    assert!(meets_wcag_aaa_normal(Rgba8::WHITE, Rgba8::BLACK));

    let same_cr = contrast_ratio(Rgba8::rgb(120, 120, 120), Rgba8::rgb(120, 120, 120));
    assert!((same_cr - 1.0).abs() < 1.0e-9);
    assert_eq!(
        evaluate_wcag(Rgba8::rgb(120, 120, 120), Rgba8::rgb(120, 120, 120)),
        WcagLevel::Fail
    );

    // Verify official Flavour palettes from TECHNICAL_DESIGN.md pass WCAG AA (>= 4.5:1).
    let adwaita_dark_bg = Rgba8::from_hex("#222226").unwrap();
    let adwaita_light_bg = Rgba8::from_hex("#FAFAFA").unwrap();
    let breeze_dark_bg = Rgba8::from_hex("#232629").unwrap();
    let breeze_accent = Rgba8::from_hex("#3DAEE9").unwrap();
    let dark_text = Rgba8::from_hex("#14161A").unwrap();

    assert!(meets_wcag_aa_normal(Rgba8::WHITE, adwaita_dark_bg));
    assert!(meets_wcag_aa_normal(dark_text, adwaita_light_bg));
    assert!(meets_wcag_aa_normal(Rgba8::WHITE, breeze_dark_bg));
    assert!(contrast_ratio(breeze_accent, breeze_dark_bg) >= WCAG_AA_NORMAL_TEXT);
    assert!(meets_wcag_aa_large(breeze_accent, breeze_dark_bg));

    // Opaque contrast is symmetric.
    let c1 = contrast_ratio(breeze_accent, breeze_dark_bg);
    let c2 = contrast_ratio(breeze_dark_bg, breeze_accent);
    assert!((c1 - c2).abs() < 1.0e-12);

    // Translucent foreground composited over background reduces contrast accordingly.
    let faint_white = Rgba8::rgba(255, 255, 255, 64);
    assert!(contrast_ratio(faint_white, Rgba8::BLACK) < contrast_ratio(Rgba8::WHITE, Rgba8::BLACK));

    assert_eq!(
        best_contrasting_text(adwaita_dark_bg, Rgba8::WHITE, dark_text),
        Rgba8::WHITE
    );
    assert_eq!(
        best_contrasting_text(adwaita_light_bg, Rgba8::WHITE, dark_text),
        dark_text
    );
}

// ---------------------------------------------------------------------------
// Domain models: FlavourId, VirtualDesktopGuid, FileAttributes, HotkeyBinding
// ---------------------------------------------------------------------------

#[test]
fn domain_identifiers_and_anti_hydration_attributes() {
    assert!(FlavourId::fluent().is_builtin());
    assert!(FlavourId::glass().is_builtin());
    assert!(FlavourId::adwaita().is_builtin());
    assert!(FlavourId::breeze().is_builtin());

    let custom = FlavourId::new("Nord_Frost-2").unwrap();
    assert_eq!(custom.as_str(), "nord_frost-2");
    assert!(!custom.is_builtin());
    assert!(FlavourId::new("../evil").is_err());
    assert!(FlavourId::new("").is_err());

    assert_eq!(
        ColorMode::Auto.resolve(ResolvedColorMode::Light),
        ResolvedColorMode::Light
    );
    assert_eq!(
        ColorMode::Dark.resolve(ResolvedColorMode::Light),
        ResolvedColorMode::Dark
    );
    assert_eq!(GenerationId::INITIAL.next().raw(), 1);

    // Virtual desktop GUID parsing & pinning filter.
    let g1 = VirtualDesktopGuid::parse("{A1B2C3D4-E5F6-4789-ABCD-0123456789EF}").unwrap();
    let g2 = VirtualDesktopGuid::parse("00000000-0000-0000-0000-000000000001").unwrap();
    assert_eq!(g1.to_string(), "a1b2c3d4-e5f6-4789-abcd-0123456789ef");
    assert!(VirtualDesktopGuid::parse("not-a-guid").is_err());

    assert!(VirtualDesktopScope::All.is_visible_on(Some(g1)));
    let pinned = VirtualDesktopScope::Pinned(vec![g1]);
    assert!(pinned.is_visible_on(Some(g1)));
    assert!(!pinned.is_visible_on(Some(g2)));
    assert!(pinned.is_visible_on(None));

    // OneDrive Files On-Demand anti-hydration flags.
    assert!(!FileAttributes::from_win32_bits(FileAttributes::WIN32_READONLY).is_cloud_only());
    assert!(FileAttributes::from_win32_bits(FileAttributes::WIN32_OFFLINE).is_cloud_only());
    assert!(FileAttributes::from_win32_bits(FileAttributes::WIN32_RECALL_ON_OPEN).is_cloud_only());
    assert!(
        FileAttributes::from_win32_bits(FileAttributes::WIN32_RECALL_ON_DATA_ACCESS)
            .is_cloud_only()
    );

    // Global hotkey parsing & canonical formatting.
    let hk_dock = HotkeyBinding::parse("win + alt + d").unwrap();
    assert_eq!(hk_dock.to_string(), "Win+Alt+D");
    let hk_settings = HotkeyBinding::parse("Win+Alt+,").unwrap();
    assert_eq!(hk_settings.to_string(), "Win+Alt+Comma");
    assert!(HotkeyBinding::parse("D").is_err());
    assert!(HotkeyBinding::parse("Win+Alt").is_err());
}

// ---------------------------------------------------------------------------
// EDID Monitor Identity & BLAKE3 Topology Fingerprint tests
// ---------------------------------------------------------------------------

#[test]
fn edid_topology_fingerprint_is_order_case_and_duplicate_invariant() {
    let k1 = MonitorKey::new(r"\\?\DISPLAY#GSM5B9F#5&12345678&0&UID4352#{e6f07b5f}").unwrap();
    let k1_lower = MonitorKey::new(r"\\?\display#gsm5b9f#5&12345678&0&uid4352#{e6f07b5f}").unwrap();
    let k2 = MonitorKey::new(r"\\?\DISPLAY#DELA1B2#4&abcdef01&0&UID256#{e6f07b5f}").unwrap();

    assert_eq!(k1, k1_lower);
    assert!(MonitorKey::new("   ").is_err());

    let fp_ab = TopologyFingerprint::from_keys([&k1, &k2]);
    let fp_ba = TopologyFingerprint::from_keys([&k2, &k1_lower]);
    let fp_dup = TopologyFingerprint::from_keys([&k2, &k1, &k2]);
    let fp_single = TopologyFingerprint::from_keys([&k1]);

    assert_eq!(fp_ab, fp_ba);
    assert_eq!(fp_ab, fp_dup);
    assert_ne!(fp_ab, fp_single);
    assert!(fp_ab.as_str().starts_with("topo_"));
    assert_eq!(fp_ab.as_str().len(), 5 + 16);
}

#[test]
fn monitor_target_parsing_resolution_and_shared_edge_detection() {
    let primary_key = MonitorKey::new(r"\\?\DISPLAY#PRIMARY#1").unwrap();
    let secondary_key = MonitorKey::new(r"\\?\DISPLAY#SECONDARY#2").unwrap();

    let monitors = vec![
        MonitorInfo {
            key: primary_key.clone(),
            friendly_name: "Built-in Display".to_owned(),
            is_primary: true,
            bounds_px: RectPx::from_xywh(0, 0, 1920, 1080),
            work_area_px: RectPx::from_xywh(0, 0, 1920, 1040),
            dpi: DpiScale::from_dpi(120),
        },
        MonitorInfo {
            key: secondary_key.clone(),
            friendly_name: "Desk 4K Monitor".to_owned(),
            is_primary: false,
            bounds_px: RectPx::from_xywh(1920, 0, 3840, 2160),
            work_area_px: RectPx::from_xywh(1920, 0, 3840, 2120),
            dpi: DpiScale::from_dpi(144),
        },
    ];

    assert_eq!(
        MonitorTarget::parse("primary").unwrap(),
        MonitorTarget::Primary
    );
    assert_eq!(
        MonitorTarget::parse("follow_cursor").unwrap(),
        MonitorTarget::FollowCursor
    );
    let parsed_edid = MonitorTarget::parse(r"edid:\\?\display#secondary#2").unwrap();
    assert_eq!(parsed_edid, MonitorTarget::Edid(secondary_key.clone()));
    assert!(MonitorTarget::parse("invalid:foo").is_err());

    assert_eq!(
        resolve_monitor(&MonitorTarget::Primary, &monitors, None)
            .unwrap()
            .key,
        primary_key
    );
    assert_eq!(
        resolve_monitor(&parsed_edid, &monitors, None).unwrap().key,
        secondary_key
    );
    assert_eq!(
        resolve_monitor(&MonitorTarget::FollowCursor, &monitors, Some((2500, 500)))
            .unwrap()
            .key,
        secondary_key
    );
    // Out-of-bounds cursor falls back to primary.
    assert_eq!(
        resolve_monitor(&MonitorTarget::FollowCursor, &monitors, Some((-500, -500)))
            .unwrap()
            .key,
        primary_key
    );

    // Shared border between primary's Right edge and secondary's Left edge.
    assert!(monitors[0].shares_edge_with(&monitors[1], ScreenEdge::Right));
    assert!(monitors[1].shares_edge_with(&monitors[0], ScreenEdge::Left));
    assert!(!monitors[0].shares_edge_with(&monitors[1], ScreenEdge::Bottom));
    assert!(!monitors[0].shares_edge_with(&monitors[0], ScreenEdge::Right));
}

// ---------------------------------------------------------------------------
// Spring physics & Cubic-Bezier easing tests
// ---------------------------------------------------------------------------

#[test]
fn spring_solver_is_frame_rate_independent_and_handles_all_three_regimes() {
    let configs = [
        SpringConfig::GLASS_MAGNIFICATION,           // underdamped
        SpringConfig::critically_damped(400.0, 1.0), // critically damped
        SpringConfig::new(100.0, 40.0, 1.0),         // overdamped (zeta = 2.0)
    ];

    for cfg in configs {
        let mut fine = SpringState::new(0.0, 0.0, 100.0);
        for _ in 0..10 {
            fine.step(0.01, &cfg);
        }

        let mut coarse = SpringState::new(0.0, 0.0, 100.0);
        coarse.step(0.10, &cfg);

        assert!(
            (fine.position - coarse.position).abs() < 1.0e-3,
            "position mismatch: fine={} vs coarse={}",
            fine.position,
            coarse.position
        );
        assert!(
            (fine.velocity - coarse.velocity).abs() < 1.0e-2,
            "velocity mismatch: fine={} vs coarse={}",
            fine.velocity,
            coarse.velocity
        );
    }
}

#[test]
fn spring_critically_damped_and_overdamped_never_overshoot_while_underdamped_bounces() {
    // Critically damped (Adwaita) settles cleanly without overshoot.
    let critical = SpringConfig::critically_damped(420.0, 1.0);
    assert!((critical.damping_ratio() - 1.0).abs() < 1.0e-5);
    let mut s_crit = SpringState::new(0.0, 0.0, 100.0);
    let mut settled = false;
    for _ in 0..300 {
        let active = s_crit.step(1.0 / 144.0, &critical);
        assert!(
            s_crit.position <= 100.01,
            "critical spring overshot: {}",
            s_crit.position
        );
        if !active {
            settled = true;
            break;
        }
    }
    assert!(settled);
    assert_eq!(s_crit.position, 100.0);
    assert_eq!(s_crit.velocity, 0.0);

    // Underdamped Glass launch bounce exhibits overshoot (> target) before settling.
    let bounce = SpringConfig::GLASS_BOUNCE;
    assert!(bounce.damping_ratio() < 1.0);
    let mut s_bounce = SpringState::new(0.0, 0.0, 100.0);
    let mut max_pos = 0.0_f32;
    let mut bounce_settled = false;
    for _ in 0..600 {
        let active = s_bounce.step(1.0 / 144.0, &bounce);
        max_pos = max_pos.max(s_bounce.position);
        if !active {
            bounce_settled = true;
            break;
        }
    }
    assert!(
        max_pos > 100.5,
        "expected underdamped overshoot, max_pos={max_pos}"
    );
    assert!(bounce_settled);
    assert_eq!(s_bounce.position, 100.0);

    // Reduced Motion snaps instantaneously in one call.
    let mut s_reduced = SpringState::new(0.0, 50.0, 100.0);
    assert!(!s_reduced.step_with_motion(0.001, &bounce, true));
    assert_eq!(s_reduced.position, 100.0);
    assert_eq!(s_reduced.velocity, 0.0);

    // Massive lag spike (10 s) remains finite and settles.
    let mut s_spike = SpringState::new(0.0, 0.0, 100.0);
    assert!(!s_spike.step(10.0, &bounce));
    assert_eq!(s_spike.position, 100.0);
}

#[test]
fn cubic_bezier_presets_are_bounded_and_monotonic() {
    for curve in [
        CubicBezier::FLUENT_DECELERATE,
        CubicBezier::BREEZE_DECELERATE,
        CubicBezier::LINEAR,
    ] {
        assert_eq!(curve.sample(0.0), 0.0);
        assert_eq!(curve.sample(1.0), 1.0);
        let mut prev = 0.0_f32;
        for step in 1..=100 {
            let t = step as f32 / 100.0;
            let y = curve.sample(t);
            assert!(y.is_finite());
            assert!(y >= prev - 1.0e-5, "non-monotonic at t={t}: {y} < {prev}");
            prev = y;
        }
    }
    assert!((CubicBezier::LINEAR.sample(0.37) - 0.37).abs() < 1.0e-5);
    assert!(CubicBezier::FLUENT_DECELERATE.sample(0.25) > 0.25);
}

// ---------------------------------------------------------------------------
// Dock magnification math tests
// ---------------------------------------------------------------------------

#[test]
fn magnification_is_symmetric_bounded_and_monotonic_for_cosine_and_parabolic() {
    for curve in [MagnificationCurve::Cosine, MagnificationCurve::Parabolic] {
        let cfg = MagnificationConfig {
            base_icon_size: 48.0,
            max_scale: 1.55,
            influence_radius: 144.0,
            spacing: 8.0,
            curve,
        };

        assert!((item_scale(0.0, &cfg) - 1.55).abs() < 1.0e-6);
        assert!((item_scale(144.0, &cfg) - 1.0).abs() < 1.0e-6);
        assert!((item_scale(500.0, &cfg) - 1.0).abs() < 1.0e-6);
        assert!(item_scale(20.0, &cfg) > item_scale(80.0, &cfg));
        assert_eq!(item_scale(f32::NAN, &cfg), 1.0);

        // Centered cursor produces exact mirror symmetry across 7 icons.
        let layout = solve_dock_magnification(7, Some(0.0), &cfg);
        assert_eq!(layout.items.len(), 7);
        assert!((layout.headroom_cross_size - 48.0 * 1.55).abs() < 1.0e-5);
        assert!((layout.items[3].center).abs() < 1.0e-5);
        assert!((layout.items[3].scale - 1.55).abs() < 1.0e-5);

        for i in 0..3 {
            let left = layout.items[i];
            let right = layout.items[6 - i];
            assert!((left.scale - right.scale).abs() < 1.0e-5);
            assert!((left.center + right.center).abs() < 1.0e-4);
        }

        // Resting layout (no cursor) keeps all items at 1.0x.
        let rest = solve_dock_magnification(5, None, &cfg);
        assert!(rest.items.iter().all(|it| (it.scale - 1.0).abs() < 1.0e-6));
        assert!((rest.total_length - (5.0 * 48.0 + 4.0 * 8.0)).abs() < 1.0e-4);
    }

    let empty = solve_dock_magnification(0, Some(0.0), &MagnificationConfig::default());
    assert!(empty.items.is_empty());
    assert_eq!(empty.total_length, 0.0);
}

// ---------------------------------------------------------------------------
// Magnetic snap alignment solver tests
// ---------------------------------------------------------------------------

#[test]
fn magnetic_snap_aligns_to_work_area_peers_and_grid_within_threshold() {
    let work_area = RectDip::new(0.0, 0.0, 1920.0, 1040.0);
    let cfg = SnapConfig::default(); // 8 DIP threshold, 8 DIP margin, 8 DIP peer gap

    // 1. Snaps to work-area left + top margins when within 8 DIP.
    let near_corner = RectDip::new(13.0, 4.0, 300.0, 220.0);
    let res = solve_magnetic_snap(near_corner, work_area, &[], &cfg);
    assert!(res.snapped_x && res.snapped_y);
    assert_eq!(res.rect, RectDip::new(8.0, 8.0, 300.0, 220.0));
    assert_eq!(res.guides.len(), 2);
    assert_eq!(res.guides[0].orientation, SnapGuideOrientation::Vertical);
    assert_eq!(res.guides[0].kind, SnapGuideKind::MonitorEdge);
    assert_eq!(res.guides[1].orientation, SnapGuideOrientation::Horizontal);

    // 2. Outside 8 DIP threshold -> no snapping.
    let far = RectDip::new(200.0, 200.0, 300.0, 220.0);
    let res_far = solve_magnetic_snap(far, work_area, &[], &cfg);
    assert!(!res_far.snapped_x && !res_far.snapped_y);
    assert_eq!(res_far.rect, far);
    assert!(res_far.guides.is_empty());

    // 3. Adjacent peer Zone gap snapping (peer right = 408, peer_gap = 8 -> target x = 416)
    //    and flush peer top alignment (peer top = 100).
    let peer = RectDip::new(108.0, 100.0, 300.0, 220.0);
    let dragged = RectDip::new(421.0, 105.0, 280.0, 200.0);
    let res_peer = solve_magnetic_snap(dragged, work_area, &[peer], &cfg);
    assert!(res_peer.snapped_x && res_peer.snapped_y);
    assert_eq!(res_peer.rect, RectDip::new(416.0, 100.0, 280.0, 200.0));
    assert!(
        res_peer
            .guides
            .iter()
            .all(|g| g.kind == SnapGuideKind::PeerEdge)
    );

    // 4. Optional grid snapping when no monitor or peer edges are nearby.
    let grid_cfg = SnapConfig {
        grid_size_dip: Some(16.0),
        ..SnapConfig::default()
    };
    let off_grid = RectDip::new(205.0, 211.0, 200.0, 150.0);
    let res_grid = solve_magnetic_snap(off_grid, work_area, &[], &grid_cfg);
    assert!(res_grid.snapped_x && res_grid.snapped_y);
    assert_eq!(res_grid.rect, RectDip::new(208.0, 208.0, 200.0, 150.0));
    assert!(
        res_grid
            .guides
            .iter()
            .all(|g| g.kind == SnapGuideKind::Grid)
    );
}

// ---------------------------------------------------------------------------
// Hexagonal ports (6 traits) & Clock tests
// ---------------------------------------------------------------------------

struct MockWindowHost {
    next_id: u64,
}

impl WindowHost for MockWindowHost {
    fn create_window(&mut self, _spec: &WindowSpec) -> CoreResult<WindowId> {
        self.next_id += 1;
        Ok(WindowId(self.next_id))
    }
    fn destroy_window(&mut self, _id: WindowId) -> CoreResult<()> {
        Ok(())
    }
    fn set_bounds(&mut self, _id: WindowId, _bounds: RectPx) -> CoreResult<()> {
        Ok(())
    }
    fn set_visible(&mut self, _id: WindowId, _visible: bool) -> CoreResult<()> {
        Ok(())
    }
    fn set_z_order(&mut self, _id: WindowId, _z_order: WindowZOrder) -> CoreResult<()> {
        Ok(())
    }
    fn set_click_through(&mut self, _id: WindowId, _enabled: bool) -> CoreResult<()> {
        Ok(())
    }
    fn monitors(&self) -> CoreResult<Vec<MonitorInfo>> {
        Ok(Vec::new())
    }
    fn current_virtual_desktop(&self) -> CoreResult<Option<VirtualDesktopGuid>> {
        Ok(None)
    }
    fn os_appearance(&self) -> CoreResult<OsAppearanceState> {
        Ok(OsAppearanceState::default())
    }
}

struct MockFileOps;

impl FileOps for MockFileOps {
    fn list_directory(&self, _dir: &Path) -> CoreResult<Vec<FileEntry>> {
        Ok(Vec::new())
    }
    fn move_items(&self, _sources: &[PathBuf], _destination_dir: &Path) -> CoreResult<()> {
        Ok(())
    }
    fn copy_items(&self, _sources: &[PathBuf], _destination_dir: &Path) -> CoreResult<()> {
        Ok(())
    }
    fn rename_item(&self, source: &Path, new_name: &str) -> CoreResult<PathBuf> {
        Ok(source.with_file_name(new_name))
    }
    fn delete_items(&self, _targets: &[PathBuf], _mode: DeleteMode) -> CoreResult<()> {
        Ok(())
    }
    fn launch(&self, _request: &LaunchRequest) -> CoreResult<()> {
        Ok(())
    }
}

struct MockIconProvider;

impl IconProvider for MockIconProvider {
    fn load_icon(&self, query: &IconQuery) -> CoreResult<IconBitmap> {
        Ok(IconBitmap {
            width: query.size_px,
            height: query.size_px,
            bgra8_premultiplied: vec![0; (query.size_px * query.size_px * 4) as usize],
            from_cache_only: query.cache_only,
        })
    }
}

struct MockCpuSensor {
    paused: bool,
}

impl SensorSource for MockCpuSensor {
    fn topic(&self) -> SensorTopic {
        SensorTopic::Cpu
    }
    fn sample(&mut self) -> CoreResult<SensorSample> {
        if self.paused {
            return Err(CoreError::Unsupported("paused".to_owned()));
        }
        Ok(SensorSample::Cpu {
            total_percent: 12.5,
            per_core_percent: vec![10.0, 15.0],
        })
    }
    fn set_paused(&mut self, paused: bool) {
        self.paused = paused;
    }
}

struct MockHttpTransport;

impl HttpTransport for MockHttpTransport {
    fn get(&self, request: &HttpRequest) -> CoreResult<HttpResponse> {
        Ok(HttpResponse {
            status_code: 200,
            final_url: request.url.clone(),
            headers: vec![("ETag".to_owned(), "\"abc123\"".to_owned())],
            body: b"ok".to_vec(),
        })
    }
}

#[test]
fn hexagonal_ports_and_clocks_work_with_deterministic_mocks() {
    let mut host = MockWindowHost { next_id: 0 };
    let wid = host
        .create_window(&WindowSpec {
            title: "Dock".to_owned(),
            role: WindowRole::Overlay,
            bounds_px: RectPx::from_xywh(0, 0, 400, 72),
            z_order: WindowZOrder::Topmost,
            click_through: false,
            visible: true,
        })
        .unwrap();
    assert_eq!(wid, WindowId(1));

    let fops = MockFileOps;
    let renamed = fops
        .rename_item(Path::new("C:/Users/Test/Desktop/old.txt"), "new.txt")
        .unwrap();
    assert_eq!(renamed, PathBuf::from("C:/Users/Test/Desktop/new.txt"));

    // IconQuery automatically enforces cache_only for cloud-only files.
    let cloud_attrs = FileAttributes::from_win32_bits(FileAttributes::WIN32_RECALL_ON_DATA_ACCESS);
    let cloud_query = IconQuery::for_file(PathBuf::from("report.pdf"), 64, cloud_attrs);
    assert!(cloud_query.cache_only);
    let icon = MockIconProvider.load_icon(&cloud_query).unwrap();
    assert!(icon.from_cache_only);

    let store_query =
        IconQuery::for_aumid("Microsoft.WindowsTerminal_8wekyb3d8bbwe!App".to_owned(), 64);
    assert!(store_query.prefer_unplated);
    assert!(matches!(store_query.target, IconTarget::Aumid(_)));

    let mut cpu = MockCpuSensor { paused: false };
    assert_eq!(cpu.topic(), SensorTopic::Cpu);
    assert!(cpu.sample().is_ok());
    cpu.set_paused(true);
    assert!(cpu.sample().is_err());

    let req = HttpRequest::get("https://api.open-meteo.com/v1/forecast")
        .with_header("Accept", "application/json");
    assert_eq!(req.timeout_ms, DEFAULT_HTTP_TIMEOUT_MS);
    assert_eq!(req.max_response_bytes, DEFAULT_MAX_HTTP_RESPONSE_BYTES);
    let resp = MockHttpTransport.get(&req).unwrap();
    assert_eq!(resp.header("etag"), Some("\"abc123\""));

    // FakeClock advances deterministically; SystemClock is monotonic.
    let fake = FakeClock::unix_epoch();
    assert_eq!(fake.now_utc(), Timestamp::UNIX_EPOCH);
    assert_eq!(fake.monotonic(), Duration::ZERO);
    fake.advance(Duration::from_secs(90));
    assert_eq!(fake.monotonic(), Duration::from_secs(90));
    assert_eq!(fake.now_utc().as_second(), 90);

    let sys = SystemClock::new();
    let t0 = sys.monotonic();
    assert!(sys.monotonic() >= t0);
}
