//! Windows click-through `ComposedOverlayWindow` host for `--debug-overlay`
//! (`P0-09`, `#![forbid(unsafe_code)]`).
//!
//! Lazily initialized strictly when `--debug-overlay` is enabled and torn down
//! immediately on disable so idle Core Runner RAM stays within `<= 8 MB`.

#![cfg(windows)]

use std::sync::Arc;
use std::time::Instant;

use ijad_core::{DpiScale, RectPx, WindowRole, WindowZOrder};
use ijad_flavour::ResolvedTheme;
use ijad_gfx::{
    ComposedOverlayWindow, CompositionDispatcher, GfxContext, GfxResult, OverlayWindowConfig,
    PresentOutcome,
};

use crate::i18n::Localizer;
use crate::overlay::debug_hud::{
    DEBUG_HUD_HEIGHT_DIP, DEBUG_HUD_WIDTH_DIP, DebugOverlayMetrics, build_debug_overlay_frame,
};

/// Margin in DIPs from the top-left of the primary work area.
const HUD_MARGIN_DIP: f32 = 16.0;

/// Live Windows DirectComposition + Direct2D `--debug-overlay` HUD window.
pub struct WindowsDebugOverlay {
    // Field drop order is deliberate: drop composed window before `GfxContext`
    // and `CompositionDispatcher`.
    surface: ComposedOverlayWindow,
    gfx: GfxContext,
    _dispatcher: CompositionDispatcher,
    last_frame_ms: f32,
}

impl WindowsDebugOverlay {
    /// Lazily initializes `CompositionDispatcher`, `GfxContext`, and a topmost
    /// full click-through (`WS_EX_TRANSPARENT`) `WS_EX_NOREDIRECTIONBITMAP`
    /// HUD window, rendering its initial telemetry frame.
    pub fn create(
        anchor_work_area_px: RectPx,
        dpi: DpiScale,
        metrics: &DebugOverlayMetrics,
        theme: &Arc<ResolvedTheme>,
        l10n: &Localizer,
    ) -> GfxResult<Self> {
        let dispatcher = CompositionDispatcher::create_on_current_thread()?;
        let mut gfx = GfxContext::new_hardware_or_warp()?;

        let mut initial_metrics = metrics.clone();
        initial_metrics.gpu_generation = Some(ijad_core::GenerationId(gfx.generation().raw()));
        initial_metrics.gpu_backend = Some(gfx.backend());

        let frame = build_debug_overlay_frame(&initial_metrics, theme, l10n);
        let margin_px = dpi.dip_to_px(HUD_MARGIN_DIP);
        let width_px = dpi.dip_to_px(DEBUG_HUD_WIDTH_DIP).max(1);
        let height_px = dpi.dip_to_px(DEBUG_HUD_HEIGHT_DIP).max(1);
        let bounds_px = RectPx::from_xywh(
            anchor_work_area_px.left + margin_px,
            anchor_work_area_px.top + margin_px,
            width_px,
            height_px,
        );

        let config = OverlayWindowConfig {
            title: l10n.text("debug-hud-title"),
            role: WindowRole::Overlay,
            bounds_px,
            z_order: WindowZOrder::Topmost,
            click_through: true,
            visible: true,
            enable_host_backdrop_attribute: true,
        };

        let mut surface = ComposedOverlayWindow::create(&config, &mut gfx, frame.material)?;
        let start = Instant::now();
        let _ = surface.present_scene(&mut gfx, &frame.scene, frame.material)?;
        let last_frame_ms = start.elapsed().as_secs_f32() * 1000.0;
        surface.update_a11y_tree(frame.a11y);

        Ok(Self {
            surface,
            gfx,
            _dispatcher: dispatcher,
            last_frame_ms,
        })
    }

    /// Re-renders the `--debug-overlay` HUD with refreshed telemetry & theme.
    pub fn refresh(
        &mut self,
        metrics: &DebugOverlayMetrics,
        theme: &Arc<ResolvedTheme>,
        l10n: &Localizer,
    ) -> GfxResult<PresentOutcome> {
        let mut live_metrics = metrics.clone();
        live_metrics.gpu_generation = Some(ijad_core::GenerationId(self.gfx.generation().raw()));
        live_metrics.gpu_backend = Some(self.gfx.backend());
        if live_metrics.frame_time_ms <= 0.0 {
            live_metrics.frame_time_ms = self.last_frame_ms;
            if self.last_frame_ms > 0.0 {
                live_metrics.fps = (1000.0 / self.last_frame_ms).min(240.0);
            }
        }

        let frame = build_debug_overlay_frame(&live_metrics, theme, l10n);
        self.surface.apply_material(&mut self.gfx, frame.material)?;
        let start = Instant::now();
        let outcome = self
            .surface
            .present_scene(&mut self.gfx, &frame.scene, frame.material)?;
        self.last_frame_ms = start.elapsed().as_secs_f32() * 1000.0;
        self.surface.update_a11y_tree(frame.a11y);
        Ok(outcome)
    }

    /// Returns the active GPU generation and backend held by the overlay.
    #[must_use]
    pub const fn gpu_info(&self) -> (ijad_core::GenerationId, ijad_gfx::GpuBackendKind) {
        (
            ijad_core::GenerationId(self.gfx.generation().raw()),
            self.gfx.backend(),
        )
    }

    /// Returns the last measured render duration in milliseconds.
    #[must_use]
    pub const fn last_frame_ms(&self) -> f32 {
        self.last_frame_ms
    }
}
