//! Isolated Windows kernel handle-count stability regression test for `ijad-gfx` (`P0-08`).
//!
//! Lives in its own integration-test binary so no concurrent tests open or close
//! unrelated OS handles while `GetProcessHandleCount` verifies zero leaks across
//! repeated WARP renders, GPU device-loss recoveries, and `OverlayWindow` lifecycles.

#![cfg(windows)]

use ijad_core::{
    AccentSource, ColorMode, DpiScale, FlavourId, OsAppearanceState, RectPx, WindowRole,
    WindowSpec, WindowZOrder,
};
use ijad_flavour::{FlavourRegistry, ThemeOverrides, ThemeResolveInput, resolve_theme};
use ijad_gfx::{OverlayWindow, OverlayWindowConfig, WarpRenderer, build_reference_card_scene};
use ijad_win32::current_process_handle_count;

fn run_one_gfx_cycle(
    renderer: &mut WarpRenderer,
    theme: &ijad_flavour::ResolvedTheme,
    cycle: usize,
) -> Result<(), Box<dyn std::error::Error>> {
    let dpi = DpiScale::STANDARD;
    let fixture = build_reference_card_scene(theme, dpi, false)?;
    for (key, bmp) in &fixture.bitmaps {
        renderer
            .context_mut()
            .seed_cpu_bitmap(key.clone(), bmp.clone());
    }

    let img = renderer.render_scene(&fixture.scene, dpi)?;
    assert!(img.visible_pixel_count() > 0);

    // Every 5th cycle, simulate a full GPU device-loss recovery.
    if cycle.is_multiple_of(5) {
        let _ = renderer.simulate_device_loss()?;
    }

    // Create, configure, and drop a real WS_EX_NOREDIRECTIONBITMAP overlay HWND + AccessKit adapter.
    let spec = WindowSpec {
        title: format!("ItsJustADock Gfx Leak Cycle {cycle}"),
        role: WindowRole::Overlay,
        bounds_px: RectPx::from_xywh(16, 16, 200, 80),
        z_order: WindowZOrder::Topmost,
        click_through: false,
        visible: false,
    };
    let overlay = OverlayWindow::create(&OverlayWindowConfig::from_window_spec(&spec))?;
    assert!(!overlay.hwnd().is_null());
    drop(overlay);

    Ok(())
}

#[test]
fn handle_count_stays_flat_across_50_warp_and_overlay_cycles() {
    let registry = FlavourRegistry::with_builtins();
    let os = OsAppearanceState::default();
    let id = FlavourId::glass();
    let overrides = ThemeOverrides::default();
    let theme = resolve_theme(&ThemeResolveInput {
        registry: &registry,
        active_flavour: &id,
        color_mode: ColorMode::Dark,
        accent_source: AccentSource::FollowWindows,
        os_state: &os,
        global_overrides: &overrides,
        module_overrides: &overrides,
    });

    let mut renderer = WarpRenderer::new().expect("WARP renderer must initialize");

    // Warm up OS D3D11/D2D1/DirectWrite/UIA one-time threadpool & factory handles.
    for i in 0..3 {
        run_one_gfx_cycle(&mut renderer, &theme, i).expect("warm-up cycle must succeed");
    }

    let baseline = current_process_handle_count().expect("GetProcessHandleCount must succeed");

    for i in 0..50 {
        run_one_gfx_cycle(&mut renderer, &theme, i).expect("gfx cycle must succeed");
    }

    let after = current_process_handle_count().expect("GetProcessHandleCount must succeed");
    let delta = after.saturating_sub(baseline);
    assert!(
        delta <= 8,
        "kernel handle leak detected across 50 WARP/device-loss/OverlayWindow cycles: baseline={baseline}, after={after}, delta={delta}"
    );
}
