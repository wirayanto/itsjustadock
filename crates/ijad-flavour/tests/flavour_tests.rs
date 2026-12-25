//! Deterministic Tier 1 unit & integration test suite for `ijad-flavour`.
//!
//! Verifies:
//! - Built-in presets (`Fluent`, `Glass`, `Adwaita`, `Breeze`) & Layer 0 fallback
//! - 5-layer `ResolvedTheme` cascade (`Arc<ResolvedTheme>`) & Mix-and-Match overrides
//! - Mandatory Layer 2 OS accessibility & eco guards (High Contrast, Transparency OFF,
//!   Battery Saver, Reduced Motion)
//! - Pure-Rust G2 continuous-curvature Squircle Bezier math (closure, 4-way symmetry,
//!   exact G2 curvature continuity, bounding containment, pathological safety)
//! - Automated WCAG 2.1 AA (`>= 4.5:1`) contrast matrix across all 4 flavours
//! - `flavour.toml` parsing, clamping, round-trip, and malformed-input rejection

use ijad_core::{
    AccentSource, ColorMode, FlavourId, HighContrastPalette, OsAppearanceState, PointDip, RectDip,
    ResolvedColorMode, Rgba8, WCAG_AA_NORMAL_TEXT,
};
use ijad_flavour::{
    FLAVOUR_SCHEMA_VERSION, FlavourError, FlavourRegistry, HIGH_CONTRAST_BORDER_WIDTH_DIP,
    IconSetKind, IndicatorStyle, MAX_BLUR_RADIUS_DIP, MAX_FLAVOUR_TOML_BYTES, MAX_FONT_SIZE_DIP,
    MotionKind, PathCommand, REDUCED_MOTION_MAX_DURATION_MS, ThemeOverrides, ThemeResolveInput,
    TooltipStyle, adwaita_manifest, all_builtin_manifests, audit_manifest_matrix,
    audit_resolved_theme, breeze_manifest, build_squircle_path, builtin_manifest,
    concentric_inner_radius, concentric_outer_radius, cubic_bezier_curvature, fluent_manifest,
    glass_manifest, parse_flavour_toml, resolve_manifest, resolve_theme, serialize_flavour_toml,
    validate_resolved_theme,
};

#[test]
fn builtin_presets_match_locked_hig_specifications() {
    let registry = FlavourRegistry::with_builtins();
    assert_eq!(registry.len(), 4);
    assert!(!registry.is_empty());

    let fluent = builtin_manifest(&FlavourId::fluent()).unwrap();
    assert_eq!(fluent.schema_version, FLAVOUR_SCHEMA_VERSION);
    assert_eq!(fluent.geometry.corner_radius_sm, 4.0);
    assert_eq!(fluent.geometry.corner_radius_md, 8.0);
    assert_eq!(fluent.geometry.corner_radius_lg, 12.0);
    assert_eq!(fluent.geometry.corner_smoothing, 0.0);
    assert_eq!(fluent.material.blur_radius, 30.0);
    assert!(fluent.material.luminosity_blend);
    assert!((fluent.material.noise_opacity - 0.02).abs() < 1e-6);
    assert_eq!(fluent.typography.ui_font, "Segoe UI Variable");
    assert_eq!(fluent.typography.icon_set, IconSetKind::FluentSystem);
    assert_eq!(fluent.idioms.indicator_style, IndicatorStyle::FluentPill);
    assert_eq!(fluent.motion.kind, MotionKind::Bezier);

    let glass = builtin_manifest(&FlavourId::glass()).unwrap();
    assert_eq!(glass.geometry.corner_smoothing, 0.6);
    assert_eq!(glass.material.blur_radius, 28.0);
    assert!((glass.material.saturation - 1.35).abs() < 1e-6);
    assert!(glass.material.specular_rim);
    assert_eq!(glass.typography.ui_font, "Inter Variable");
    assert_eq!(glass.typography.icon_set, IconSetKind::Lucide);
    assert!((glass.typography.icon_stroke_width - 1.5).abs() < 1e-6);
    assert!(glass.motion.magnification_default);
    assert!((glass.motion.magnification_scale - 1.55).abs() < 1e-6);
    assert_eq!(glass.idioms.indicator_style, IndicatorStyle::Dot);
    assert_eq!(
        glass.idioms.tooltip_style,
        TooltipStyle::FloatingPillWithBeak
    );

    let adwaita = builtin_manifest(&FlavourId::adwaita()).unwrap();
    assert_eq!(adwaita.material.blur_radius, 0.0);
    assert_eq!(adwaita.typography.ui_font, "Inter Variable");
    assert!((adwaita.typography.icon_stroke_width - 2.0).abs() < 1e-6);
    assert_eq!(adwaita.motion.kind, MotionKind::Spring);
    // Critically damped: zeta = 41 / (2 * sqrt(420)) ~= 1.0003
    let zeta = adwaita.motion.primary_spring().damping_ratio();
    assert!(
        (zeta - 1.0).abs() < 0.01,
        "expected zeta ~= 1.0, got {zeta}"
    );

    let breeze = builtin_manifest(&FlavourId::breeze()).unwrap();
    assert_eq!(breeze.material.blur_radius, 14.0);
    assert!(breeze.material.auto_defloat_default);
    assert_eq!(breeze.typography.ui_font, "Noto Sans Variable");
    assert!((breeze.typography.icon_stroke_width - 1.25).abs() < 1e-6);
    assert_eq!(breeze.idioms.indicator_style, IndicatorStyle::OuterEdgeBar);
}

#[test]
fn five_layer_cascade_precedence_and_fallback_work_deterministically() {
    let registry = FlavourRegistry::with_builtins();
    let os_light = OsAppearanceState {
        color_mode: ResolvedColorMode::Light,
        accent_color: Rgba8::rgb(0xE8, 0x11, 0x23),
        ..OsAppearanceState::default()
    };

    // Layer 0 fallback: unknown flavour ID gracefully resolves to Fluent.
    let missing = FlavourId::new("nonexistent-community-pack").unwrap();
    let fallback_theme = resolve_theme(&ThemeResolveInput {
        registry: &registry,
        active_flavour: &missing,
        color_mode: ColorMode::Auto,
        accent_source: AccentSource::FollowWindows,
        os_state: &os_light,
        global_overrides: &ThemeOverrides::default(),
        module_overrides: &ThemeOverrides::default(),
    });
    assert_eq!(fallback_theme.flavour_id, FlavourId::fluent());
    assert_eq!(fallback_theme.color_mode, ResolvedColorMode::Light);
    assert_eq!(fallback_theme.palette.accent, Rgba8::rgb(0xE8, 0x11, 0x23));
    assert!(!fallback_theme.typography.requires_private_ui_font);
    assert!(fallback_theme.material.use_host_backdrop);

    // Layer 3 global mix-and-match overrides over Glass:
    // Glass + auto_defloat = true + Segoe UI Variable + FlavourNative accent.
    let global = ThemeOverrides {
        auto_defloat: Some(true),
        ui_font: Some("Segoe UI Variable".to_owned()),
        accent_source: Some(AccentSource::FlavourNative),
        blur_radius: Some(22.0),
        ..ThemeOverrides::default()
    };

    // Layer 4 per-Dock overrides take precedence over Layer 3 (e.g., Monitor 2 Dock).
    let module = ThemeOverrides {
        blur_radius: Some(12.0),
        magnification_enabled: Some(false),
        color_mode: Some(ColorMode::Dark),
        ..ThemeOverrides::default()
    };

    let resolved = resolve_theme(&ThemeResolveInput {
        registry: &registry,
        active_flavour: &FlavourId::glass(),
        color_mode: ColorMode::Auto,
        accent_source: AccentSource::FollowWindows,
        os_state: &os_light,
        global_overrides: &global,
        module_overrides: &module,
    });

    assert_eq!(resolved.flavour_id, FlavourId::glass());
    assert_eq!(resolved.color_mode, ResolvedColorMode::Dark);
    assert_eq!(resolved.material.blur_radius, 12.0);
    assert!(resolved.material.auto_defloat);
    assert_eq!(resolved.typography.ui_font, "Segoe UI Variable");
    assert!(!resolved.typography.requires_private_ui_font);
    assert!(!resolved.motion.magnification_enabled);
    assert_eq!(
        resolved.palette.accent,
        glass_manifest().palette.dark.accent
    );

    // Layer 4 per-Dock flavour override (Monitor 2 Dock running Fluent while global is Glass).
    let monitor2_dock = ThemeOverrides {
        flavour_id: Some(FlavourId::fluent()),
        ..ThemeOverrides::default()
    };
    let dock2_theme = resolve_theme(&ThemeResolveInput {
        registry: &registry,
        active_flavour: &FlavourId::glass(),
        color_mode: ColorMode::Dark,
        accent_source: AccentSource::FlavourNative,
        os_state: &os_light,
        global_overrides: &ThemeOverrides::default(),
        module_overrides: &monitor2_dock,
    });
    assert_eq!(dock2_theme.flavour_id, FlavourId::fluent());
    assert_eq!(dock2_theme.indicator_style, IndicatorStyle::FluentPill);
    assert!(dock2_theme.geometry.uses_rounded_rect_fast_path());
}

#[test]
fn mandatory_layer2_os_accessibility_and_eco_guards_cannot_be_bypassed() {
    let registry = FlavourRegistry::with_builtins();
    let aggressive_overrides = ThemeOverrides {
        blur_radius: Some(40.0),
        specular_rim: Some(true),
        noise_opacity: Some(0.1),
        magnification_enabled: Some(true),
        magnification_scale: Some(2.0),
        ..ThemeOverrides::default()
    };

    // 1. High Contrast ON overrides all 4 flavours and aggressive user overrides.
    let hc_palette = HighContrastPalette {
        window_bg: Rgba8::rgb(0x00, 0x00, 0x00),
        window_text: Rgba8::rgb(0xFF, 0xFF, 0xFF),
        highlight: Rgba8::rgb(0x1A, 0xEB, 0xFF),
        highlight_text: Rgba8::rgb(0x00, 0x00, 0x00),
        border: Rgba8::rgb(0xFF, 0xFF, 0x00),
    };
    let hc_os = OsAppearanceState {
        high_contrast: true,
        high_contrast_palette: Some(hc_palette),
        ..OsAppearanceState::default()
    };

    for manifest in all_builtin_manifests() {
        let theme = resolve_manifest(
            &manifest,
            ColorMode::Auto,
            AccentSource::FollowWindows,
            &hc_os,
            &aggressive_overrides,
            &aggressive_overrides,
        );
        assert!(theme.accessibility.high_contrast);
        assert_eq!(theme.material.blur_radius, 0.0);
        assert!(!theme.material.use_host_backdrop);
        assert!(!theme.material.specular_rim);
        assert_eq!(theme.material.noise_opacity, 0.0);
        assert_eq!(theme.geometry.border_width, HIGH_CONTRAST_BORDER_WIDTH_DIP);
        assert_eq!(theme.palette.surface_tint, hc_palette.window_bg);
        assert_eq!(theme.palette.text_primary, hc_palette.window_text);
        assert_eq!(theme.palette.accent, hc_palette.highlight);
        assert_eq!(theme.palette.accent_text, hc_palette.highlight_text);
        assert_eq!(theme.palette.border, hc_palette.border);
    }

    // 2. Transparency OFF disables backdrop blur, elevates surface alpha, preserves Squircle.
    let no_transparency_os = OsAppearanceState {
        transparency_enabled: false,
        ..OsAppearanceState::default()
    };
    let glass_eco = resolve_theme(&ThemeResolveInput {
        registry: &registry,
        active_flavour: &FlavourId::glass(),
        color_mode: ColorMode::Dark,
        accent_source: AccentSource::FlavourNative,
        os_state: &no_transparency_os,
        global_overrides: &aggressive_overrides,
        module_overrides: &ThemeOverrides::default(),
    });
    assert!(glass_eco.accessibility.eco_transparency_fallback);
    assert_eq!(glass_eco.material.blur_radius, 0.0);
    assert!(!glass_eco.material.use_host_backdrop);
    assert!(glass_eco.palette.surface_tint.a >= 242);
    assert!((glass_eco.geometry.corner_smoothing - 0.6).abs() < 1e-6);

    // 3. Battery Saver triggers Eco fallback by default, and can be opted out explicitly.
    let battery_os = OsAppearanceState {
        battery_saver: true,
        ..OsAppearanceState::default()
    };
    let default_eco = resolve_theme(&ThemeResolveInput {
        registry: &registry,
        active_flavour: &FlavourId::fluent(),
        color_mode: ColorMode::Dark,
        accent_source: AccentSource::FollowWindows,
        os_state: &battery_os,
        global_overrides: &ThemeOverrides::default(),
        module_overrides: &ThemeOverrides::default(),
    });
    assert!(default_eco.accessibility.eco_transparency_fallback);
    assert_eq!(default_eco.material.blur_radius, 0.0);

    let opt_out_eco = resolve_theme(&ThemeResolveInput {
        registry: &registry,
        active_flavour: &FlavourId::fluent(),
        color_mode: ColorMode::Dark,
        accent_source: AccentSource::FollowWindows,
        os_state: &battery_os,
        global_overrides: &ThemeOverrides {
            eco_on_battery_saver: Some(false),
            ..ThemeOverrides::default()
        },
        module_overrides: &ThemeOverrides::default(),
    });
    assert!(!opt_out_eco.accessibility.eco_transparency_fallback);
    assert_eq!(opt_out_eco.material.blur_radius, 30.0);

    // 4. Reduced Motion disables magnification oscillation and caps duration <= 80 ms.
    let reduced_motion_os = OsAppearanceState {
        reduced_motion: true,
        ..OsAppearanceState::default()
    };
    let calm_glass = resolve_theme(&ThemeResolveInput {
        registry: &registry,
        active_flavour: &FlavourId::glass(),
        color_mode: ColorMode::Dark,
        accent_source: AccentSource::FlavourNative,
        os_state: &reduced_motion_os,
        global_overrides: &aggressive_overrides,
        module_overrides: &ThemeOverrides::default(),
    });
    assert!(calm_glass.accessibility.reduced_motion);
    assert!(!calm_glass.motion.magnification_enabled);
    assert!(calm_glass.motion.duration_ms <= REDUCED_MOTION_MAX_DURATION_MS);

    // 5. Adwaita matte default bypasses HostBackdropBrush even with transparency enabled.
    let adwaita_default = resolve_theme(&ThemeResolveInput {
        registry: &registry,
        active_flavour: &FlavourId::adwaita(),
        color_mode: ColorMode::Dark,
        accent_source: AccentSource::FlavourNative,
        os_state: &OsAppearanceState::default(),
        global_overrides: &ThemeOverrides::default(),
        module_overrides: &ThemeOverrides::default(),
    });
    assert_eq!(adwaita_default.material.blur_radius, 0.0);
    assert!(!adwaita_default.material.use_host_backdrop);
    assert!(adwaita_default.typography.requires_private_ui_font);
}

#[test]
fn squircle_paths_are_closed_bounded_and_four_way_symmetric() {
    let rects = [
        RectDip::new(0.0, 0.0, 120.0, 120.0),
        RectDip::new(16.5, 24.25, 480.0, 64.0),
        RectDip::new(-100.0, 50.0, 56.0, 320.0),
        RectDip::new(0.0, 0.0, 48.0, 48.0),
    ];
    let smoothings = [0.0_f32, 0.25, 0.6, 0.85, 1.0];

    for rect in rects {
        let cx = rect.x + rect.width * 0.5;
        let cy = rect.y + rect.height * 0.5;

        for smoothing in smoothings {
            let path = build_squircle_path(rect, 18.0, smoothing);
            assert!(path.is_closed(), "path must be closed");
            assert!(path.all_points_finite(), "all path points must be finite");

            if smoothing == 0.0 {
                assert!(path.uses_rounded_rect_fast_path());
            } else {
                assert!(!path.uses_rounded_rect_fast_path());
            }

            // Exact start == end closure before `PathCommand::Close`.
            let start = path.start_point().unwrap();
            let end = path.end_point().unwrap();
            assert!(
                (start.x - end.x).abs() < 1e-3 && (start.y - end.y).abs() < 1e-3,
                "path start {start:?} != end {end:?}"
            );

            // Sampled points stay strictly inside the bounding rectangle.
            let samples = path.sample_points(16);
            assert!(!samples.is_empty());
            for pt in &samples {
                assert!(
                    pt.x >= rect.left() - 1e-3
                        && pt.x <= rect.right() + 1e-3
                        && pt.y >= rect.top() - 1e-3
                        && pt.y <= rect.bottom() + 1e-3,
                    "point {pt:?} escaped rect {rect:?}"
                );
            }

            // 4-way reflection symmetry: horizontal mirror, vertical mirror, and 180-deg rotation.
            for pt in &samples {
                let mirror_h = PointDip::new(2.0 * cx - pt.x, pt.y);
                let mirror_v = PointDip::new(pt.x, 2.0 * cy - pt.y);
                let rot_180 = PointDip::new(2.0 * cx - pt.x, 2.0 * cy - pt.y);

                for target in [mirror_h, mirror_v, rot_180] {
                    let min_dist = samples
                        .iter()
                        .map(|cand| ((cand.x - target.x).hypot(cand.y - target.y)) as f64)
                        .fold(f64::INFINITY, f64::min);
                    assert!(
                        min_dist < 5e-2,
                        "symmetry violation (dist={min_dist}) for rect={rect:?}, smoothing={smoothing}, target={target:?}"
                    );
                }
            }
        }
    }
}

#[test]
fn squircle_corners_satisfy_exact_g2_curvature_continuity() {
    let rect = RectDip::new(0.0, 0.0, 240.0, 120.0);
    let radius = 20.0_f32;
    let expected_arc_curvature = 1.0 / f64::from(radius);

    for smoothing in [0.3_f32, 0.6, 0.9, 1.0] {
        let path = build_squircle_path(rect, radius, smoothing);

        // Extract the first corner (Top-Right): starts after initial MoveTo + top LineTo.
        let mut current = PointDip::new(0.0, 0.0);
        let mut corner_cubics = Vec::new();
        for cmd in &path.commands {
            match *cmd {
                PathCommand::MoveTo(p) => current = p,
                PathCommand::LineTo(p) => {
                    if !corner_cubics.is_empty() {
                        break;
                    }
                    current = p;
                }
                PathCommand::CubicTo { ctrl1, ctrl2, to } => {
                    corner_cubics.push((current, ctrl1, ctrl2, to));
                    current = to;
                }
                PathCommand::Close => break,
            }
        }

        if smoothing < 1.0 {
            assert_eq!(corner_cubics.len(), 3);
        } else {
            assert_eq!(corner_cubics.len(), 2);
        }

        let (p0, p1, p2, p3) = corner_cubics[0];
        let kappa_start = cubic_bezier_curvature(p0, p1, p2, p3, 0.0);
        let kappa_arc_join = cubic_bezier_curvature(p0, p1, p2, p3, 1.0);

        assert!(
            kappa_start < 1e-5,
            "straight-edge join must have zero curvature (G2), got {kappa_start} for s={smoothing}"
        );
        assert!(
            (kappa_arc_join - expected_arc_curvature).abs() < 1e-3,
            "arc join curvature must equal 1/r ({expected_arc_curvature}), got {kappa_arc_join} for s={smoothing}"
        );

        let (q0, q1, q2, q3) = *corner_cubics.last().unwrap();
        let kappa_exit_start = cubic_bezier_curvature(q0, q1, q2, q3, 0.0);
        let kappa_exit_end = cubic_bezier_curvature(q0, q1, q2, q3, 1.0);

        assert!(
            (kappa_exit_start - expected_arc_curvature).abs() < 1e-3,
            "exit arc join curvature must equal 1/r ({expected_arc_curvature}), got {kappa_exit_start} for s={smoothing}"
        );
        assert!(
            kappa_exit_end < 1e-5,
            "exit straight-edge join must have zero curvature (G2), got {kappa_exit_end} for s={smoothing}"
        );
    }
}

#[test]
fn squircle_handles_pathological_inputs_and_concentric_helpers() {
    let empty = build_squircle_path(RectDip::new(0.0, 0.0, 0.0, 40.0), 12.0, 0.6);
    assert!(empty.commands.is_empty());
    assert!(empty.all_points_finite());

    let sharp = build_squircle_path(RectDip::new(0.0, 0.0, 100.0, 50.0), 0.0, 0.6);
    assert!(sharp.is_closed());
    assert!(sharp.uses_rounded_rect_fast_path());
    assert_eq!(sharp.effective_radius, 0.0);

    let hostile = build_squircle_path(
        RectDip::new(f32::NAN, f32::INFINITY, 80.0, 40.0),
        f32::INFINITY,
        f32::NAN,
    );
    assert!(hostile.is_closed());
    assert!(hostile.all_points_finite());

    // Oversized radius clamps cleanly to min(w, h) / 2.
    let pill = build_squircle_path(RectDip::new(0.0, 0.0, 120.0, 40.0), 500.0, 0.8);
    assert!(pill.is_closed());
    assert!(pill.all_points_finite());
    assert!((pill.effective_radius - 20.0).abs() < 1e-4);
    assert!(pill.sampled_bounding_box(8).is_some());

    assert_eq!(concentric_outer_radius(12.0, 8.0), 20.0);
    assert_eq!(concentric_inner_radius(20.0, 8.0), 12.0);
    assert_eq!(concentric_inner_radius(6.0, 10.0), 0.0);
    assert_eq!(concentric_outer_radius(f32::NAN, -5.0), 0.0);
}

#[test]
fn all_four_builtin_flavours_pass_wcag_aa_contrast_matrix() {
    for manifest in all_builtin_manifests() {
        let reports = audit_manifest_matrix(&manifest);
        assert_eq!(reports.len(), 5);

        for report in reports {
            assert!(
                report.is_compliant(),
                "WCAG AA failure in `{}` ({:?}, hc={}, eco={}): {:?}",
                report.flavour_id,
                report.color_mode,
                report.high_contrast,
                report.eco_transparency_fallback,
                report.violations()
            );
            assert!(report.min_ratio() >= WCAG_AA_NORMAL_TEXT);
            assert!(report.into_result().is_ok());
        }
    }

    // Verify Glass specifically executes the adaptive scrim checks against both white & black wallpapers.
    let glass_dark = resolve_manifest(
        &glass_manifest(),
        ColorMode::Dark,
        AccentSource::FlavourNative,
        &OsAppearanceState::default(),
        &ThemeOverrides::default(),
        &ThemeOverrides::default(),
    );
    assert!(glass_dark.requires_adaptive_scrim());
    let report = validate_resolved_theme(&glass_dark).unwrap();
    assert_eq!(report.checks.len(), 9);

    // Verify `accent_text` satisfies WCAG AA >= 4.5:1 across arbitrary user accent colors.
    let sample_accents = [
        Rgba8::rgb(0x00, 0x00, 0x00),
        Rgba8::rgb(0xFF, 0xFF, 0xFF),
        Rgba8::rgb(0x76, 0x76, 0x76),
        Rgba8::rgb(0xFF, 0xD7, 0x00),
        Rgba8::rgb(0x00, 0x78, 0xD4),
        Rgba8::rgb(0xE8, 0x11, 0x23),
        Rgba8::rgb(0x10, 0x7C, 0x10),
    ];
    for accent in sample_accents {
        let resolved = resolve_manifest(
            &fluent_manifest(),
            ColorMode::Dark,
            AccentSource::Custom(accent),
            &OsAppearanceState::default(),
            &ThemeOverrides::default(),
            &ThemeOverrides::default(),
        );
        assert!(validate_resolved_theme(&resolved).is_ok());
    }
}

#[test]
fn wcag_validator_detects_low_contrast_custom_palettes() {
    let mut bad = adwaita_manifest();
    bad.palette.dark.text_primary = Rgba8::rgb(0x33, 0x33, 0x38);
    bad.palette.dark.text_secondary = Rgba8::rgb(0x28, 0x28, 0x2C);

    let resolved = resolve_manifest(
        &bad,
        ColorMode::Dark,
        AccentSource::FlavourNative,
        &OsAppearanceState::default(),
        &ThemeOverrides::default(),
        &ThemeOverrides::default(),
    );
    let report = audit_resolved_theme(&resolved);
    assert!(!report.is_compliant());
    assert_eq!(report.violations().len(), 4);

    let err = validate_resolved_theme(&resolved).unwrap_err();
    assert_eq!(err, FlavourError::WcagContrastFailed { violations: 4 });
}

#[test]
fn flavour_toml_parses_spec_example_round_trips_and_rejects_invalid_manifests() {
    // Exact minimal schema excerpt from `TECHNICAL_DESIGN.md` Section 7.2.
    let spec_toml = r##"
schema_version = 1
id = "glass"
name = "Glass"
author = "ItsJustADock Contributors"
license = "MPL-2.0"

[geometry]
corner_radius_sm = 8.0
corner_radius_md = 14.0
corner_radius_lg = 20.0
corner_smoothing = 0.6
dock_floating_gap = 10.0

[material]
blur_radius = 28.0
saturation = 1.35
specular_rim = true
noise_opacity = 0.0
auto_defloat_default = false

[typography]
ui_font = "Inter Variable"
mono_font = "JetBrains Mono Variable"
icon_set = "lucide"
icon_stroke_width = 1.5

[motion]
kind = "spring"
stiffness = 380.0
damping = 28.0
magnification_default = true
magnification_scale = 1.55

[palette.dark]
surface_tint = "#1A1C222E"
text_primary = "#FFFFFF"
text_secondary = "#C8CCD4"
accent = "#4DA3FF"
border = "#FFFFFF38"

[palette.light]
surface_tint = "#F6F8FC38"
text_primary = "#14161A"
text_secondary = "#454A54"
accent = "#0066CC"
border = "#0000001F"
"##;

    let parsed = parse_flavour_toml(spec_toml).unwrap();
    assert_eq!(parsed.id, FlavourId::glass());
    assert_eq!(
        parsed.palette.dark.surface_tint,
        Rgba8::rgba(0x1A, 0x1C, 0x22, 0x2E)
    );
    assert_eq!(parsed.palette.light.accent, Rgba8::rgb(0x00, 0x66, 0xCC));

    // Round-trip all 4 official presets through TOML serialization.
    for manifest in [
        fluent_manifest(),
        glass_manifest(),
        adwaita_manifest(),
        breeze_manifest(),
    ] {
        let toml_text = serialize_flavour_toml(&manifest).unwrap();
        let round_tripped = parse_flavour_toml(&toml_text).unwrap();
        assert_eq!(round_tripped, manifest);
    }

    // Hostile out-of-range numeric values are clamped cleanly.
    let clamped_toml = spec_toml
        .replace("id = \"glass\"", "id = \"custom-frost\"")
        .replace("blur_radius = 28.0", "blur_radius = 9999.0")
        .replace("corner_smoothing = 0.6", "corner_smoothing = 42.0")
        .replace(
            "icon_stroke_width = 1.5",
            "icon_stroke_width = 99.0\nbase_font_size = 500.0",
        );
    let clamped = parse_flavour_toml(&clamped_toml).unwrap();
    assert_eq!(clamped.material.blur_radius, MAX_BLUR_RADIUS_DIP);
    assert_eq!(clamped.geometry.corner_smoothing, 1.0);
    assert_eq!(clamped.typography.base_font_size, MAX_FONT_SIZE_DIP);

    // Custom manifest registers cleanly, while built-in IDs cannot be overwritten.
    let mut registry = FlavourRegistry::with_builtins();
    registry.register_custom(clamped.clone()).unwrap();
    assert!(registry.require(&clamped.id).is_ok());
    assert!(registry.register_custom(fluent_manifest()).is_err());

    // Reject unsupported schema_version.
    let bad_ver = spec_toml.replace("schema_version = 1", "schema_version = 99");
    assert!(matches!(
        parse_flavour_toml(&bad_ver),
        Err(FlavourError::UnsupportedSchemaVersion {
            found: 99,
            supported: 1
        })
    ));

    // Reject path-traversal ID slug.
    let bad_id = spec_toml.replace("id = \"glass\"", "id = \"../evil\"");
    assert!(matches!(
        parse_flavour_toml(&bad_id),
        Err(FlavourError::InvalidManifestField { field: "id", .. })
    ));

    // Reject oversized manifest (> 256 KB).
    let oversized = " ".repeat(MAX_FLAVOUR_TOML_BYTES + 1);
    assert!(matches!(
        parse_flavour_toml(&oversized),
        Err(FlavourError::InvalidManifestField {
            field: "flavour.toml",
            ..
        })
    ));
}
