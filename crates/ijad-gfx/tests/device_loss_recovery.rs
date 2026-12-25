//! Tier 2 Windows-native GPU `GenerationId` device-loss recovery, dual-layer
//! `WS_EX_NOREDIRECTIONBITMAP` overlay HWND, and `accesskit_windows` integration tests
//! (`P0-08`, runs on both `windows-latest` x64 and `windows-11-arm` ARM64).

#![cfg(windows)]

use accesskit::{Action, NodeId, Role};
use ijad_core::{
    AccentSource, ColorMode, DpiScale, FlavourId, OsAppearanceState, RectDip, RectPx, WindowRole,
    WindowSpec, WindowZOrder,
};
use ijad_flavour::{FlavourRegistry, ThemeOverrides, ThemeResolveInput, resolve_theme};
use ijad_gfx::{
    A11yNodeSpec, A11yTreeSnapshot, DeviceLostReason, GenerationId, HitTestPolicy, OverlayWindow,
    OverlayWindowConfig, ROOT_NODE_ID, WIN32_WS_EX_NOACTIVATE, WIN32_WS_EX_NOREDIRECTIONBITMAP,
    WIN32_WS_EX_TOOLWINDOW, WIN32_WS_EX_TRANSPARENT, WarpRenderer, build_reference_card_scene,
    compare_golden_images,
};

fn glass_dark_theme() -> std::sync::Arc<ijad_flavour::ResolvedTheme> {
    let registry = FlavourRegistry::with_builtins();
    let os = OsAppearanceState::default();
    let id = FlavourId::glass();
    let overrides = ThemeOverrides::default();
    let input = ThemeResolveInput {
        registry: &registry,
        active_flavour: &id,
        color_mode: ColorMode::Dark,
        accent_source: AccentSource::FollowWindows,
        os_state: &os,
        global_overrides: &overrides,
        module_overrides: &overrides,
    };
    resolve_theme(&input)
}

#[test]
fn simulated_device_loss_bumps_generation_purges_gpu_caches_and_preserves_output() {
    let mut renderer = WarpRenderer::new().expect("WARP renderer must initialize");
    assert_eq!(renderer.generation(), GenerationId::INITIAL);

    let theme = glass_dark_theme();
    let dpi = DpiScale::from_dpi(144);
    let fixture =
        build_reference_card_scene(&theme, dpi, false).expect("Glass reference card must build");

    // Seed Tier-1 CPU RAM bitmap cache once.
    for (key, bmp) in &fixture.bitmaps {
        assert!(
            renderer
                .context_mut()
                .seed_cpu_bitmap(key.clone(), bmp.clone())
        );
    }

    // Frame 1 at gen#1 populates Tier-2 GPU VRAM bitmap cache + Direct2D Squircle Path cache.
    let before = renderer
        .render_scene(&fixture.scene, dpi)
        .expect("pre-loss WARP frame must succeed");
    assert_eq!(renderer.context().bitmaps().cpu_stats().entries, 1);
    assert_eq!(renderer.context().bitmaps().gpu_stats().entries, 1);
    assert!(
        renderer.context().squircles().stats().entries >= 1,
        "Glass flavour should populate cached Direct2D Squircle geometries"
    );

    // Simulated GPU device loss #1 -> gen#2
    let report1 = renderer
        .simulate_device_loss()
        .expect("simulated device-loss recovery must succeed");
    assert_eq!(report1.previous_generation, GenerationId::new(1));
    assert_eq!(report1.new_generation, GenerationId::new(2));
    assert_eq!(report1.reason, DeviceLostReason::Simulated);
    assert_eq!(report1.purged_gpu_bitmaps, 1);
    assert!(report1.purged_geometries >= 1);
    assert_eq!(renderer.generation(), GenerationId::new(2));

    // Tier-2 VRAM caches are completely empty while Tier-1 CPU RAM cache stayed warm!
    assert_eq!(renderer.context().bitmaps().gpu_stats().entries, 0);
    assert_eq!(renderer.context().squircles().stats().entries, 0);
    assert_eq!(renderer.context().bitmaps().cpu_stats().entries, 1);

    // Re-render WITHOUT re-seeding Tier-1 CPU cache -> must re-upload cleanly and match pixel-for-pixel.
    let after1 = renderer
        .render_scene(&fixture.scene, dpi)
        .expect("post-recovery WARP frame must succeed");
    assert_eq!(renderer.context().bitmaps().gpu_stats().entries, 1);
    assert!(renderer.context().squircles().stats().entries >= 1);

    let diff1 = compare_golden_images(&after1, &before, 0).expect("golden diff must succeed");
    assert!(
        diff1.is_exact_match(),
        "post-recovery frame differed from pre-loss golden frame: {diff1:?}"
    );

    // Simulated DXGI_ERROR_DEVICE_REMOVED recovery #2 -> gen#3
    let report2 = renderer
        .recover_from_device_loss(DeviceLostReason::DeviceRemoved)
        .expect("second device-loss recovery must succeed");
    assert_eq!(report2.previous_generation, GenerationId::new(2));
    assert_eq!(report2.new_generation, GenerationId::new(3));
    assert_eq!(renderer.context().recovery_state().recovery_count(), 2);

    let after2 = renderer
        .render_scene(&fixture.scene, dpi)
        .expect("post-second-recovery WARP frame must succeed");
    let diff2 = compare_golden_images(&after2, &before, 0).expect("golden diff must succeed");
    assert!(diff2.is_exact_match());
}

#[test]
fn overlay_window_configures_noredirectionbitmap_hostbackdrop_clickthrough_and_accesskit() {
    let spec = WindowSpec {
        title: "ItsJustADock P0-08 Overlay Test".to_owned(),
        role: WindowRole::Overlay,
        bounds_px: RectPx::from_xywh(40, 40, 320, 112),
        z_order: WindowZOrder::Topmost,
        click_through: false,
        visible: false,
    };
    let config = OverlayWindowConfig::from_window_spec(&spec);
    let overlay =
        OverlayWindow::create(&config).expect("WS_EX_NOREDIRECTIONBITMAP overlay must create");

    assert!(!overlay.hwnd().is_null());
    assert_ne!(overlay.window_id().0, 0);

    // Verify mandatory WS_EX_NOREDIRECTIONBITMAP | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE bits.
    let ex_style = overlay.extended_style_bits();
    assert_ne!(
        ex_style & WIN32_WS_EX_NOREDIRECTIONBITMAP,
        0,
        "WS_EX_NOREDIRECTIONBITMAP must be set on overlay HWND"
    );
    assert_ne!(
        ex_style & WIN32_WS_EX_TOOLWINDOW,
        0,
        "WS_EX_TOOLWINDOW must be set so overlay never appears in Alt+Tab"
    );
    assert_ne!(
        ex_style & WIN32_WS_EX_NOACTIVATE,
        0,
        "WS_EX_NOACTIVATE must be set so overlay never steals foreground focus"
    );
    assert_eq!(ex_style & WIN32_WS_EX_TRANSPARENT, 0);

    // DwmSetWindowAttribute(DWMWA_USE_HOSTBACKDROPBRUSH) was invoked during creation.
    assert!(overlay.host_backdrop_attribute_hresult().is_some());

    // Toggle full click-through (WS_EX_TRANSPARENT) on and off cleanly.
    overlay.set_click_through(true);
    assert_ne!(overlay.extended_style_bits() & WIN32_WS_EX_TRANSPARENT, 0);
    overlay.set_click_through(false);
    assert_eq!(overlay.extended_style_bits() & WIN32_WS_EX_TRANSPARENT, 0);

    // Update partial hit-test regions & AccessKit UI Automation tree cleanly.
    overlay.set_hit_test_policy(HitTestPolicy {
        click_through: false,
        regions_dip: vec![RectDip::new(8.0, 8.0, 304.0, 96.0)],
    });

    let btn_id = NodeId(2);
    overlay.update_a11y_tree(A11yTreeSnapshot {
        root_id: ROOT_NODE_ID,
        focus_id: ROOT_NODE_ID,
        nodes: vec![
            A11yNodeSpec::new(
                ROOT_NODE_ID,
                Role::Window,
                "ItsJustADock Overlay",
                RectDip::new(0.0, 0.0, 320.0, 112.0),
            )
            .with_children([btn_id]),
            A11yNodeSpec::new(
                btn_id,
                Role::Button,
                "Launch Item",
                RectDip::new(16.0, 16.0, 48.0, 48.0),
            )
            .with_action(Action::Click)
            .with_action(Action::Focus),
        ],
    });
    assert!(overlay.drain_a11y_actions().is_empty());

    // Bounds & Z-order updates succeed cleanly.
    overlay
        .set_bounds(RectPx::from_xywh(60, 60, 360, 120))
        .expect("set_bounds must succeed");
    overlay
        .set_z_order(WindowZOrder::Bottom)
        .expect("set_z_order(Bottom) must succeed");

    drop(overlay);
}
