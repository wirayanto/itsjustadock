//! Headless Direct2D **WARP** off-screen rendering backend (`TECHNICAL_DESIGN.md`
//! Section 4.4 & Section 9.3).
//!
//! Uses `windows-canvas 0.101::GpuDevice::new_warp()` + `RenderTarget` and runs
//! the **exact same** [`render_scene_into_session`] Direct2D/DirectWrite drawing
//! pipeline used by live `CompositionDrawingSurface` windows, reading back
//! deterministic 32-bit pixels for `x64` & `ARM64` CI golden snapshot verification.

#![cfg(windows)]

use ijad_core::DpiScale;

use crate::d2d::{enforce_grayscale_text_aa, render_scene_into_session};
use crate::device::{DeviceLostReason, GenerationId, GfxContext, RecoveryReport};
use crate::error::{GfxError, GfxResult};
use crate::scene::RenderScene;
use crate::warp::png::RgbaImage;
use crate::winrt_bindings::D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE;

/// Headless Direct2D **WARP** renderer owning a software [`GfxContext`].
pub struct WarpRenderer {
    ctx: GfxContext,
}

impl WarpRenderer {
    /// Initializes a deterministic software Direct2D **WARP** rendering backend.
    pub fn new() -> GfxResult<Self> {
        Ok(Self {
            ctx: GfxContext::new_warp()?,
        })
    }

    /// Returns the active GPU [`GenerationId`].
    #[must_use]
    pub const fn generation(&self) -> GenerationId {
        self.ctx.generation()
    }

    /// Borrows the underlying [`GfxContext`].
    #[must_use]
    pub const fn context(&self) -> &GfxContext {
        &self.ctx
    }

    /// Mutably borrows the underlying [`GfxContext`] (e.g., to seed CPU bitmaps
    /// or inspect 2-tier LRU cache statistics).
    pub fn context_mut(&mut self) -> &mut GfxContext {
        &mut self.ctx
    }

    /// Triggers a simulated GPU device-loss recovery cycle on the WARP context,
    /// purging Tier-2 VRAM caches and Squircle path geometries while preserving
    /// Tier-1 CPU RAM bitmaps.
    pub fn simulate_device_loss(&mut self) -> GfxResult<RecoveryReport> {
        self.ctx.simulate_device_loss()
    }

    /// Triggers recovery for a specific [`DeviceLostReason`].
    pub fn recover_from_device_loss(
        &mut self,
        reason: DeviceLostReason,
    ) -> GfxResult<RecoveryReport> {
        self.ctx.recover_from_device_loss(reason)
    }

    /// Verifies that Direct2D enforces `D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE` on an
    /// off-screen WARP render target (zero ClearType on transparent surfaces).
    pub fn verify_grayscale_text_aa(&self) -> GfxResult<bool> {
        let target = self
            .ctx
            .gpu_device()
            .create_render_target(16, 16)
            .map_err(|err| GfxError::Direct2D {
                api: "GpuDevice::create_render_target",
                detail: err.to_string(),
            })?;

        let mut verified = false;
        let mut inner_err: Option<GfxError> = None;
        target
            .draw(|session| {
                match enforce_grayscale_text_aa(session) {
                    Ok(mode) => verified = mode == D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE,
                    Err(err) => inner_err = Some(err),
                }
                Ok(())
            })
            .map_err(|err| GfxError::Direct2D {
                api: "RenderTarget::draw",
                detail: err.to_string(),
            })?;

        if let Some(err) = inner_err {
            return Err(err);
        }
        Ok(verified)
    }

    /// Renders `scene` at `dpi` into a physical-pixel off-screen WARP `RenderTarget`
    /// and reads back a straight RGBA8 [`RgbaImage`].
    pub fn render_scene(&mut self, scene: &RenderScene, dpi: DpiScale) -> GfxResult<RgbaImage> {
        render_scene_warp(&mut self.ctx, scene, dpi)
    }
}

/// Renders `scene` at `dpi` using an existing [`GfxContext`] onto an off-screen
/// Direct2D `RenderTarget` and returns the decoded straight RGBA8 [`RgbaImage`].
pub fn render_scene_warp(
    ctx: &mut GfxContext,
    scene: &RenderScene,
    dpi: DpiScale,
) -> GfxResult<RgbaImage> {
    let width_px = dpi.dip_to_px(scene.size_dip.width).max(0) as u32;
    let height_px = dpi.dip_to_px(scene.size_dip.height).max(0) as u32;
    if width_px == 0 || height_px == 0 {
        return Err(GfxError::InvalidDimension {
            width: width_px,
            height: height_px,
        });
    }

    let target = ctx
        .gpu_device()
        .create_render_target(width_px, height_px)
        .map_err(|err| GfxError::Direct2D {
            api: "GpuDevice::create_render_target",
            detail: err.to_string(),
        })?;

    let mut inner_error: Option<GfxError> = None;
    target
        .draw(|session| {
            if let Err(err) = render_scene_into_session(ctx, session, scene, dpi) {
                inner_error = Some(err);
            }
            Ok(())
        })
        .map_err(|err| {
            if let Some(reason) = DeviceLostReason::from_hresult(err.code().0) {
                GfxError::DeviceLost {
                    reason,
                    hresult: Some(err.code().0),
                }
            } else {
                GfxError::Direct2D {
                    api: "RenderTarget::draw",
                    detail: err.to_string(),
                }
            }
        })?;

    if let Some(err) = inner_error {
        return Err(err);
    }

    let bgra = target.read_pixels().map_err(|err| GfxError::Direct2D {
        api: "RenderTarget::read_pixels",
        detail: err.to_string(),
    })?;

    RgbaImage::from_premultiplied_bgra(width_px, height_px, &bgra)
}
