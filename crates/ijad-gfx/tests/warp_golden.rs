//! Tier 2 Windows-native headless Direct2D **WARP** golden rendering verification
//! (`P0-08`, runs on both `windows-latest` x64 and `windows-11-arm` ARM64).

#![cfg(windows)]

use std::collections::HashSet;

use ijad_core::{
    AccentSource, ColorMode, DpiScale, FlavourId, HighContrastPalette, OsAppearanceState,
    ResolvedColorMode,
};
use ijad_flavour::{FlavourRegistry, ThemeOverrides, ThemeResolveInput, resolve_theme};
use ijad_gfx::{
    REFERENCE_CARD_HEIGHT_DIP, REFERENCE_CARD_WIDTH_DIP, RgbaImage, WarpRenderer,
    build_reference_card_scene, compare_golden_images,
};

fn resolve_variant(
    id: FlavourId,
    color_mode: ResolvedColorMode,
    high_contrast: bool,
) -> std::sync::Arc<ijad_flavour::ResolvedTheme> {
    let registry = FlavourRegistry::with_builtins();
    let os = OsAppearanceState {
        color_mode,
        high_contrast,
        high_contrast_palette: high_contrast.then(HighContrastPalette::default),
        ..OsAppearanceState::default()
    };
    let overrides = ThemeOverrides::default();
    let input = ThemeResolveInput {
        registry: &registry,
        active_flavour: &id,
        color_mode: ColorMode::Auto,
        accent_source: AccentSource::FollowWindows,
        os_state: &os,
        global_overrides: &overrides,
        module_overrides: &overrides,
    };
    resolve_theme(&input)
}

#[test]
fn warp_enforces_grayscale_text_aa_zero_cleartype() {
    let renderer = WarpRenderer::new().expect("WARP renderer must initialize");
    assert!(
        renderer
            .verify_grayscale_text_aa()
            .expect("grayscale AA query must succeed"),
        "Direct2D per-pixel alpha surfaces must strictly enforce D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE"
    );
}

#[test]
fn warp_golden_renders_all_nine_flavour_variants_and_multi_dpi_deterministically() {
    let mut renderer = WarpRenderer::new().expect("WARP renderer must initialize");

    let variants = [
        (FlavourId::fluent(), ResolvedColorMode::Dark, false),
        (FlavourId::fluent(), ResolvedColorMode::Light, false),
        (FlavourId::glass(), ResolvedColorMode::Dark, false),
        (FlavourId::glass(), ResolvedColorMode::Light, false),
        (FlavourId::adwaita(), ResolvedColorMode::Dark, false),
        (FlavourId::adwaita(), ResolvedColorMode::Light, false),
        (FlavourId::breeze(), ResolvedColorMode::Dark, false),
        (FlavourId::breeze(), ResolvedColorMode::Light, false),
        (FlavourId::fluent(), ResolvedColorMode::Dark, true),
    ];

    for dpi_raw in [96u32, 144u32] {
        let dpi = DpiScale::from_dpi(dpi_raw);
        let expected_w = dpi.dip_to_px(REFERENCE_CARD_WIDTH_DIP) as u32;
        let expected_h = dpi.dip_to_px(REFERENCE_CARD_HEIGHT_DIP) as u32;
        let mut seen_hashes = HashSet::new();

        for (flavour_id, mode, high_contrast) in &variants {
            let theme = resolve_variant(flavour_id.clone(), *mode, *high_contrast);
            let fixture = build_reference_card_scene(&theme, dpi, false)
                .expect("reference card fixture must build");

            for (key, bmp) in &fixture.bitmaps {
                renderer
                    .context_mut()
                    .seed_cpu_bitmap(key.clone(), bmp.clone());
            }

            let rendered = renderer
                .render_scene(&fixture.scene, dpi)
                .expect("WARP golden frame must render");

            assert_eq!(rendered.width(), expected_w);
            assert_eq!(rendered.height(), expected_h);

            // Outer 8-DIP margin corner must remain fully transparent (per-pixel alpha preserved).
            let corner = rendered.pixel(0, 0).expect("pixel (0, 0) in bounds");
            assert_eq!(
                corner[3], 0,
                "outer corner should remain transparent for {flavour_id:?}/{mode:?}"
            );

            // Card interior must be visibly rendered (> 50% of frame covered).
            let total_px = (expected_w as usize) * (expected_h as usize);
            let visible_px = rendered.visible_pixel_count();
            assert!(
                visible_px * 2 > total_px,
                "expected > 50% visible card coverage for {flavour_id:?}/{mode:?}, got {visible_px}/{total_px}"
            );

            // PNG encode/decode round-trip must match pixel-for-pixel.
            let png_bytes = rendered.encode_png().expect("PNG encoding must succeed");
            let decoded = RgbaImage::decode_png(&png_bytes).expect("PNG decoding must succeed");
            let roundtrip =
                compare_golden_images(&decoded, &rendered, 0).expect("golden diff must succeed");
            assert!(roundtrip.is_exact_match());

            // Second WARP pass on the exact same scene must be pixel-identical.
            let repeat = renderer
                .render_scene(&fixture.scene, dpi)
                .expect("repeat WARP frame must render");
            let determinism = compare_golden_images(&repeat, &rendered, 0)
                .expect("determinism diff must succeed");
            assert!(
                determinism.is_exact_match(),
                "WARP output drifted across repeated frames: {determinism:?}"
            );

            seen_hashes.insert(rendered.blake3_hex());
        }

        // All 9 variants (4 Flavours x Dark/Light + High Contrast) must render distinctly.
        assert_eq!(
            seen_hashes.len(),
            variants.len(),
            "expected all 9 Flavour/mode/HC variants at {dpi_raw} DPI to produce distinct visuals"
        );
    }
}

#[test]
fn warp_debug_overlay_draws_visible_taffy_wireframes() {
    let mut renderer = WarpRenderer::new().expect("WARP renderer must initialize");
    let theme = resolve_variant(FlavourId::glass(), ResolvedColorMode::Dark, false);
    let dpi = DpiScale::STANDARD;

    let normal_fix = build_reference_card_scene(&theme, dpi, false).unwrap();
    let debug_fix = build_reference_card_scene(&theme, dpi, true).unwrap();
    for (key, bmp) in &normal_fix.bitmaps {
        renderer
            .context_mut()
            .seed_cpu_bitmap(key.clone(), bmp.clone());
    }

    let normal_img = renderer.render_scene(&normal_fix.scene, dpi).unwrap();
    let debug_img = renderer.render_scene(&debug_fix.scene, dpi).unwrap();

    let diff = compare_golden_images(&debug_img, &normal_img, 0).unwrap();
    assert!(
        diff.differing_pixels > 100,
        "expected --debug-overlay wireframes to visibly paint Taffy bounding boxes, diff={diff:?}"
    );
}
