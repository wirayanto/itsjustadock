//! Dual-layer `Windows.UI.Composition` host (`TECHNICAL_DESIGN.md` Section 4.2):
//!
//! - **Layer A — Backdrop `SpriteVisual`:** Uses `ICompositor3::CreateHostBackdropBrush()`
//!   plus a tint overlay when `blur_radius > 0.0` (`Fluent`, `Glass`, `Breeze`),
//!   or bypasses `HostBackdropBrush` with a zero-cost `CompositionColorBrush` when
//!   `blur_radius == 0.0` (`Adwaita`, High Contrast, Transparency OFF / Eco).
//! - **Clip Geometry:** Uses `CompositionRoundedRectangleGeometry` when
//!   `corner_smoothing == 0.0`, and G2 Squircle `CompositionPathGeometry` via
//!   our audited COM `IGeometrySource2DInterop` bridge when `corner_smoothing > 0.0`.
//! - **Layer B — Foreground `CompositionDrawingSurface`:** Drawn via
//!   `windows-canvas::DrawingSession` with mandatory `GRAYSCALE` DirectWrite AA
//!   and automatic `GenerationId` GPU device-loss rebinding (`SetRenderingDevice`).

#![cfg(windows)]

use core::ffi::c_void;
use core::mem::{DropGuard, offset_of};
use core::ptr::null_mut;
use std::sync::atomic::{AtomicU32, Ordering};

use ijad_core::{DpiScale, RectDip, Rgba8};
use ijad_win32::catch_ffi_panic;
use windows_canvas::{DrawingSession, Matrix3x2, is_device_lost};
use windows_composition::DispatcherQueueController;
use windows_core::{GUID, HRESULT, IInspectable, IUnknown, IUnknown_Vtbl, Interface};
use windows_numerics::Vector2;

use crate::d2d::renderer::render_scene_into_session;
use crate::device::{DeviceLostReason, GenerationId, GfxContext, RecoveryReport};
use crate::error::{GfxError, GfxResult};
use crate::scene::{BackdropMaterialSpec, RenderScene};
use crate::winrt_bindings::{
    Color, CompositionBorderMode, CompositionBrush, CompositionClip, CompositionColorBrush,
    CompositionDrawingSurface, CompositionGeometry, CompositionPath, CompositionStretch,
    CompositionTarget, Compositor, ContainerVisual, DirectXAlphaMode, DirectXPixelFormat,
    ICompositionDrawingSurfaceInterop, ICompositionGraphicsDevice,
    ICompositionGraphicsDeviceInterop, ICompositionSurface, ICompositor, ICompositor3,
    ICompositor5, ICompositor6, ICompositorDesktopInterop, ICompositorInterop, ID2D1DeviceContext,
    ID2D1Geometry, IGeometrySource2D, IGeometrySource2D_Vtbl, IVisual, IVisual2, POINT, SIZE, Size,
    SpriteVisual, Visual,
};

/// Official Windows SDK `<windows.graphics.interop.h>` IID for `IGeometrySource2DInterop`.
const IID_IGEOMETRY_SOURCE_2D_INTEROP: GUID =
    GUID::from_u128(0x0657_af73_53fd_47cf_84ff_c849_2d2a_80a3);

const S_OK: HRESULT = HRESULT(0);
const E_NOINTERFACE: HRESULT = HRESULT(0x8000_4002_u32 as i32);
const E_POINTER: HRESULT = HRESULT(0x8000_4003_u32 as i32);
const E_NOTIMPL: HRESULT = HRESULT(0x8000_4001_u32 as i32);

/// Outcome of presenting a [`RenderScene`] into a [`DualLayerComposition`] host.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PresentOutcome {
    /// Frame was drawn and presented without GPU device loss.
    Presented {
        /// Active GPU generation under which the frame rendered.
        generation: GenerationId,
    },
    /// GPU device loss occurred during draw/present, recovery succeeded, and the
    /// frame was re-rendered cleanly on the replacement device.
    RecoveredAndPresented(RecoveryReport),
}

/// Thread-local dispatcher queue owner required before creating a WinRT [`Compositor`].
///
/// Wraps `windows_composition::DispatcherQueueController` via RAII.
pub struct CompositionDispatcher {
    _controller: DispatcherQueueController,
}

impl CompositionDispatcher {
    /// Ensures a Windows `DispatcherQueue` exists on the current UI STA thread.
    pub fn create_on_current_thread() -> GfxResult<Self> {
        let controller = DispatcherQueueController::create_on_current_thread().map_err(|err| {
            GfxError::Composition {
                api: "DispatcherQueueController::create_on_current_thread",
                detail: err.to_string(),
            }
        })?;
        Ok(Self {
            _controller: controller,
        })
    }
}

/// Dual-layer `Windows.UI.Composition` visual tree attached to an overlay `HWND`.
pub struct DualLayerComposition {
    compositor: Compositor,
    _target: CompositionTarget,
    root_visual: ContainerVisual,
    backdrop_visual: SpriteVisual,
    tint_visual: SpriteVisual,
    _foreground_visual: SpriteVisual,
    _graphics_device: ICompositionGraphicsDevice,
    graphics_interop: ICompositionGraphicsDeviceInterop,
    _drawing_surface: CompositionDrawingSurface,
    surface_interop: ICompositionDrawingSurfaceInterop,
    host_backdrop_active: bool,
    squircle_clip_active: bool,
    width_px: u32,
    height_px: u32,
    dpi: DpiScale,
}

impl DualLayerComposition {
    /// Attaches a dual-layer DirectComposition visual tree to a live
    /// `WS_EX_NOREDIRECTIONBITMAP` `hwnd`.
    ///
    /// # Safety
    ///
    /// `hwnd` must be a valid, live top-level window handle owned by the calling
    /// STA thread with a live `DispatcherQueue`, and must outlive the returned
    /// [`DualLayerComposition`].
    pub unsafe fn attach_to_hwnd(
        hwnd: *mut c_void,
        ctx: &mut GfxContext,
        width_px: u32,
        height_px: u32,
        dpi: DpiScale,
        is_topmost: bool,
        material: BackdropMaterialSpec,
    ) -> GfxResult<Self> {
        if hwnd.is_null() {
            return Err(GfxError::InvalidParameter {
                name: "hwnd",
                reason: "overlay HWND must be non-null".to_owned(),
            });
        }
        if width_px == 0 || height_px == 0 {
            return Err(GfxError::InvalidDimension {
                width: width_px,
                height: height_px,
            });
        }

        let compositor = Compositor::new().map_err(|err| GfxError::Composition {
            api: "Compositor::new",
            detail: err.to_string(),
        })?;
        let desktop_interop: ICompositorDesktopInterop =
            compositor.cast().map_err(|err| GfxError::Composition {
                api: "Compositor::cast<ICompositorDesktopInterop>",
                detail: err.to_string(),
            })?;

        // SAFETY: Caller guarantees `hwnd` is a valid, live window handle owned by
        // this STA thread and will outlive the created `DesktopWindowTarget`.
        let desktop_target = unsafe {
            desktop_interop
                .CreateDesktopWindowTarget(hwnd.cast(), is_topmost)
                .map_err(|err| GfxError::Composition {
                    api: "ICompositorDesktopInterop::CreateDesktopWindowTarget",
                    detail: err.to_string(),
                })?
        };
        let target: CompositionTarget =
            desktop_target.cast().map_err(|err| GfxError::Composition {
                api: "IDesktopWindowTarget::cast<CompositionTarget>",
                detail: err.to_string(),
            })?;

        let comp: ICompositor = compositor.cast().map_err(|err| GfxError::Composition {
            api: "Compositor::cast<ICompositor>",
            detail: err.to_string(),
        })?;
        let root_visual = comp
            .CreateContainerVisual()
            .map_err(|err| GfxError::Composition {
                api: "ICompositor::CreateContainerVisual",
                detail: err.to_string(),
            })?;
        let backdrop_visual = comp
            .CreateSpriteVisual()
            .map_err(|err| GfxError::Composition {
                api: "ICompositor::CreateSpriteVisual(backdrop)",
                detail: err.to_string(),
            })?;
        let tint_visual = comp
            .CreateSpriteVisual()
            .map_err(|err| GfxError::Composition {
                api: "ICompositor::CreateSpriteVisual(tint)",
                detail: err.to_string(),
            })?;
        let foreground_visual = comp
            .CreateSpriteVisual()
            .map_err(|err| GfxError::Composition {
                api: "ICompositor::CreateSpriteVisual(foreground)",
                detail: err.to_string(),
            })?;

        // Configure relative 100% sizing for Layer A + Layer B children.
        for visual in [&backdrop_visual, &tint_visual, &foreground_visual] {
            let v2: IVisual2 = visual.cast().map_err(|err| GfxError::Composition {
                api: "SpriteVisual::cast<IVisual2>",
                detail: err.to_string(),
            })?;
            v2.SetRelativeSizeAdjustment(Vector2::new(1.0, 1.0))
                .map_err(|err| GfxError::Composition {
                    api: "IVisual2::SetRelativeSizeAdjustment",
                    detail: err.to_string(),
                })?;
        }

        // Soft antialiasing on clipped edges prevents jagged Squircle borders.
        let root_iv: IVisual = root_visual.cast().map_err(|err| GfxError::Composition {
            api: "ContainerVisual::cast<IVisual>",
            detail: err.to_string(),
        })?;
        let _ = root_iv.SetBorderMode(CompositionBorderMode::Soft);

        // Bind Direct2D device to CompositionGraphicsDevice for Layer B.
        let comp_interop: ICompositorInterop =
            compositor.cast().map_err(|err| GfxError::Composition {
                api: "Compositor::cast<ICompositorInterop>",
                detail: err.to_string(),
            })?;
        let d2d_unknown: &IUnknown = ctx.gpu_device().d2d_device().into();
        // SAFETY: `d2d_unknown` is a valid `ID2D1Device` owned by `GfxContext`.
        let graphics_device = unsafe {
            comp_interop
                .CreateGraphicsDevice(d2d_unknown)
                .map_err(|err| GfxError::Composition {
                    api: "ICompositorInterop::CreateGraphicsDevice",
                    detail: err.to_string(),
                })?
        };
        let graphics_interop: ICompositionGraphicsDeviceInterop =
            graphics_device
                .cast()
                .map_err(|err| GfxError::Composition {
                    api: "ICompositionGraphicsDevice::cast<ICompositionGraphicsDeviceInterop>",
                    detail: err.to_string(),
                })?;

        let drawing_surface = graphics_device
            .CreateDrawingSurface(
                Size {
                    width: width_px as f32,
                    height: height_px as f32,
                },
                DirectXPixelFormat::B8G8R8A8UIntNormalized,
                DirectXAlphaMode::Premultiplied,
            )
            .map_err(|err| GfxError::Composition {
                api: "ICompositionGraphicsDevice::CreateDrawingSurface",
                detail: err.to_string(),
            })?;
        let surface_interop: ICompositionDrawingSurfaceInterop =
            drawing_surface
                .cast()
                .map_err(|err| GfxError::Composition {
                    api: "CompositionDrawingSurface::cast<ICompositionDrawingSurfaceInterop>",
                    detail: err.to_string(),
                })?;

        let comp_surface: ICompositionSurface =
            drawing_surface
                .cast()
                .map_err(|err| GfxError::Composition {
                    api: "CompositionDrawingSurface::cast<ICompositionSurface>",
                    detail: err.to_string(),
                })?;
        let surface_brush = comp
            .CreateSurfaceBrushWithSurface(&comp_surface)
            .map_err(|err| GfxError::Composition {
                api: "ICompositor::CreateSurfaceBrushWithSurface",
                detail: err.to_string(),
            })?;
        let _ = surface_brush.SetStretch(CompositionStretch::Fill);
        let fg_brush: CompositionBrush =
            surface_brush.cast().map_err(|err| GfxError::Composition {
                api: "CompositionSurfaceBrush::cast<CompositionBrush>",
                detail: err.to_string(),
            })?;
        foreground_visual
            .SetBrush(&fg_brush)
            .map_err(|err| GfxError::Composition {
                api: "SpriteVisual::SetBrush(foreground)",
                detail: err.to_string(),
            })?;

        // Stack children bottom-to-top: Layer A backdrop -> tint -> Layer B foreground.
        let children = root_visual
            .Children()
            .map_err(|err| GfxError::Composition {
                api: "ContainerVisual::Children",
                detail: err.to_string(),
            })?;
        let backdrop_v: Visual = backdrop_visual
            .cast()
            .map_err(|err| GfxError::Composition {
                api: "SpriteVisual::cast<Visual>",
                detail: err.to_string(),
            })?;
        let tint_v: Visual = tint_visual.cast().map_err(|err| GfxError::Composition {
            api: "SpriteVisual::cast<Visual>",
            detail: err.to_string(),
        })?;
        let fg_v: Visual = foreground_visual
            .cast()
            .map_err(|err| GfxError::Composition {
                api: "SpriteVisual::cast<Visual>",
                detail: err.to_string(),
            })?;
        children
            .InsertAtTop(&backdrop_v)
            .map_err(|err| GfxError::Composition {
                api: "VisualCollection::InsertAtTop(backdrop)",
                detail: err.to_string(),
            })?;
        children
            .InsertAtTop(&tint_v)
            .map_err(|err| GfxError::Composition {
                api: "VisualCollection::InsertAtTop(tint)",
                detail: err.to_string(),
            })?;
        children
            .InsertAtTop(&fg_v)
            .map_err(|err| GfxError::Composition {
                api: "VisualCollection::InsertAtTop(foreground)",
                detail: err.to_string(),
            })?;

        let root_as_visual: Visual = root_visual.cast().map_err(|err| GfxError::Composition {
            api: "ContainerVisual::cast<Visual>",
            detail: err.to_string(),
        })?;
        target
            .SetRoot(&root_as_visual)
            .map_err(|err| GfxError::Composition {
                api: "CompositionTarget::SetRoot",
                detail: err.to_string(),
            })?;

        let mut host = Self {
            compositor,
            _target: target,
            root_visual,
            backdrop_visual,
            tint_visual,
            _foreground_visual: foreground_visual,
            _graphics_device: graphics_device,
            graphics_interop,
            _drawing_surface: drawing_surface,
            surface_interop,
            host_backdrop_active: false,
            squircle_clip_active: false,
            width_px,
            height_px,
            dpi,
        };
        host.apply_size_dip()?;
        host.apply_material(ctx, material)?;
        Ok(host)
    }

    /// Returns `true` when Layer A currently uses `HostBackdropBrush` (`blur_radius > 0.0`).
    #[must_use]
    pub const fn host_backdrop_active(&self) -> bool {
        self.host_backdrop_active
    }

    /// Returns `true` when Layer A clip uses a G2 Squircle `CompositionPathGeometry`.
    #[must_use]
    pub const fn squircle_clip_active(&self) -> bool {
        self.squircle_clip_active
    }

    /// Applies Layer-A material (`HostBackdropBrush` vs zero-cost `CompositionColorBrush`)
    /// and outer clip (`CompositionRoundedRectangleGeometry` vs G2 Squircle `CompositionPathGeometry`).
    pub fn apply_material(
        &mut self,
        ctx: &mut GfxContext,
        material: BackdropMaterialSpec,
    ) -> GfxResult<()> {
        let comp: ICompositor = self
            .compositor
            .cast()
            .map_err(|err| GfxError::Composition {
                api: "Compositor::cast<ICompositor>",
                detail: err.to_string(),
            })?;

        if material.use_host_backdrop {
            let comp3: ICompositor3 =
                self.compositor
                    .cast()
                    .map_err(|err| GfxError::Composition {
                        api: "Compositor::cast<ICompositor3>",
                        detail: err.to_string(),
                    })?;
            let host_brush =
                comp3
                    .CreateHostBackdropBrush()
                    .map_err(|err| GfxError::Composition {
                        api: "ICompositor3::CreateHostBackdropBrush",
                        detail: err.to_string(),
                    })?;
            let backdrop_brush: CompositionBrush =
                host_brush.cast().map_err(|err| GfxError::Composition {
                    api: "CompositionBackdropBrush::cast<CompositionBrush>",
                    detail: err.to_string(),
                })?;
            self.backdrop_visual
                .SetBrush(&backdrop_brush)
                .map_err(|err| GfxError::Composition {
                    api: "SpriteVisual::SetBrush(HostBackdrop)",
                    detail: err.to_string(),
                })?;

            let tint_brush = create_color_brush(&comp, material.tint_color)?;
            self.tint_visual
                .SetBrush(&tint_brush)
                .map_err(|err| GfxError::Composition {
                    api: "SpriteVisual::SetBrush(tint)",
                    detail: err.to_string(),
                })?;
            let tint_v: IVisual = self
                .tint_visual
                .cast()
                .map_err(|err| GfxError::Composition {
                    api: "SpriteVisual::cast<IVisual>",
                    detail: err.to_string(),
                })?;
            let _ = tint_v.SetIsVisible(true);
            self.host_backdrop_active = true;
        } else {
            // Zero-cost matte solid surface (`Adwaita`, High Contrast, Transparency OFF / Eco):
            // bypasses HostBackdropBrush sampling completely.
            let solid_brush = create_color_brush(&comp, material.solid_color)?;
            self.backdrop_visual
                .SetBrush(&solid_brush)
                .map_err(|err| GfxError::Composition {
                    api: "SpriteVisual::SetBrush(solid)",
                    detail: err.to_string(),
                })?;
            let tint_v: IVisual = self
                .tint_visual
                .cast()
                .map_err(|err| GfxError::Composition {
                    api: "SpriteVisual::cast<IVisual>",
                    detail: err.to_string(),
                })?;
            let _ = tint_v.SetIsVisible(false);
            self.host_backdrop_active = false;
        }

        self.apply_clip(ctx, material)
    }

    /// Resizes Layer A visual bounds, clip geometry, and Layer B `CompositionDrawingSurface`.
    pub fn resize(
        &mut self,
        ctx: &mut GfxContext,
        width_px: u32,
        height_px: u32,
        dpi: DpiScale,
        material: BackdropMaterialSpec,
    ) -> GfxResult<()> {
        if width_px == 0 || height_px == 0 {
            return Err(GfxError::InvalidDimension {
                width: width_px,
                height: height_px,
            });
        }
        self.width_px = width_px;
        self.height_px = height_px;
        self.dpi = dpi;

        // SAFETY: `surface_interop` is a live COM `ICompositionDrawingSurfaceInterop`
        // owned by `self` and dimensions are verified positive.
        let hr = unsafe {
            self.surface_interop.Resize(SIZE {
                cx: width_px as i32,
                cy: height_px as i32,
            })
        };
        hr.ok().map_err(|err| GfxError::Composition {
            api: "ICompositionDrawingSurfaceInterop::Resize",
            detail: err.to_string(),
        })?;

        self.apply_size_dip()?;
        self.apply_clip(ctx, material)
    }

    /// Rebinds `CompositionGraphicsDevice` to `ctx`'s newly recreated Direct2D
    /// device after GPU device loss (`TECHNICAL_DESIGN.md` Section 4.4).
    pub fn rebind_device(&self, ctx: &GfxContext) -> GfxResult<()> {
        let d2d_unknown: &IUnknown = ctx.gpu_device().d2d_device().into();
        // SAFETY: `self.graphics_interop` is a live Composition graphics device
        // interop interface, and `d2d_unknown` is a live `ID2D1Device`.
        let hr = unsafe { self.graphics_interop.SetRenderingDevice(d2d_unknown) };
        hr.ok().map_err(|err| GfxError::Composition {
            api: "ICompositionGraphicsDeviceInterop::SetRenderingDevice",
            detail: err.to_string(),
        })
    }

    /// Draws `scene` into Layer B (`CompositionDrawingSurface`) using the shared
    /// Direct2D renderer. Returns `Ok(false)` if GPU device loss was reported.
    pub fn draw_scene(
        &self,
        ctx: &mut GfxContext,
        scene: &RenderScene,
        dpi: DpiScale,
    ) -> GfxResult<bool> {
        let mut offset = POINT::default();
        // SAFETY: `self.surface_interop` is a valid `ICompositionDrawingSurfaceInterop`
        // owned by this STA thread; `offset` is a valid writable `POINT`.
        let d2d_ctx: ID2D1DeviceContext = match unsafe {
            self.surface_interop
                .BeginDraw::<ID2D1DeviceContext>(None, &mut offset)
        } {
            Ok(dc) => dc,
            Err(err) if is_device_lost(err.code()) => return Ok(false),
            Err(err) => {
                return Err(GfxError::Composition {
                    api: "ICompositionDrawingSurfaceInterop::BeginDraw",
                    detail: err.to_string(),
                });
            }
        };

        // Guarantee `EndDraw` runs even if `render_scene_into_session` returns early.
        let end_guard = DropGuard::new(&self.surface_interop, |interop| {
            // SAFETY: `BeginDraw` succeeded above and `EndDraw` has not yet been called.
            unsafe {
                let _ = interop.EndDraw();
            }
        });

        let draw_result = {
            let translation = Matrix3x2::translation(offset.x as f32, offset.y as f32);
            let session = DrawingSession::from_borrowed_context_with_dpi(
                &d2d_ctx,
                translation,
                dpi.dpi() as f32,
            );
            render_scene_into_session(ctx, &session, scene, dpi)
        };

        let interop = DropGuard::dismiss(end_guard);
        // SAFETY: `BeginDraw` succeeded above and the borrowed `DrawingSession` has dropped.
        let end_hr = unsafe { interop.EndDraw() };

        if is_device_lost(end_hr) {
            return Ok(false);
        }
        if let Err(GfxError::DeviceLost { .. }) = draw_result {
            return Ok(false);
        }
        end_hr.ok().map_err(|err| GfxError::Composition {
            api: "ICompositionDrawingSurfaceInterop::EndDraw",
            detail: err.to_string(),
        })?;
        draw_result?;
        Ok(true)
    }

    /// Draws `scene` into Layer B and automatically recovers + rebinds on GPU
    /// device loss (`Ok(false)`), retrying once on the replacement device.
    pub fn draw_scene_with_recovery(
        &mut self,
        ctx: &mut GfxContext,
        scene: &RenderScene,
        dpi: DpiScale,
        material: BackdropMaterialSpec,
    ) -> GfxResult<PresentOutcome> {
        if self.draw_scene(ctx, scene, dpi)? {
            return Ok(PresentOutcome::Presented {
                generation: ctx.generation(),
            });
        }

        let report = ctx.recover_from_device_loss(DeviceLostReason::RecreateTarget)?;
        self.rebind_device(ctx)?;
        self.apply_clip(ctx, material)?;

        let retried = self.draw_scene(ctx, scene, dpi)?;
        if !retried {
            return Err(GfxError::DeviceLost {
                reason: DeviceLostReason::RecreateTarget,
                hresult: None,
            });
        }
        Ok(PresentOutcome::RecoveredAndPresented(report))
    }

    fn apply_size_dip(&self) -> GfxResult<()> {
        let w_dip = self.dpi.px_to_dip(self.width_px as i32);
        let h_dip = self.dpi.px_to_dip(self.height_px as i32);
        let root_iv: IVisual = self
            .root_visual
            .cast()
            .map_err(|err| GfxError::Composition {
                api: "ContainerVisual::cast<IVisual>",
                detail: err.to_string(),
            })?;
        root_iv
            .SetSize(Vector2::new(w_dip, h_dip))
            .map_err(|err| GfxError::Composition {
                api: "IVisual::SetSize",
                detail: err.to_string(),
            })
    }

    fn apply_clip(
        &mut self,
        ctx: &mut GfxContext,
        material: BackdropMaterialSpec,
    ) -> GfxResult<()> {
        let w_dip = self.dpi.px_to_dip(self.width_px as i32);
        let h_dip = self.dpi.px_to_dip(self.height_px as i32);
        let comp5: ICompositor5 = self
            .compositor
            .cast()
            .map_err(|err| GfxError::Composition {
                api: "Compositor::cast<ICompositor5>",
                detail: err.to_string(),
            })?;
        let comp6: ICompositor6 = self
            .compositor
            .cast()
            .map_err(|err| GfxError::Composition {
                api: "Compositor::cast<ICompositor6>",
                detail: err.to_string(),
            })?;

        let (geometry, used_squircle): (CompositionGeometry, bool) = if !material
            .uses_rounded_rect_clip_fast_path()
            && material.corner_radius_dip > f32::EPSILON
        {
            match build_squircle_composition_geometry(
                &comp5,
                ctx,
                RectDip::new(0.0, 0.0, w_dip, h_dip),
                material.corner_radius_dip,
                material.corner_smoothing,
            ) {
                Ok(geom) => (geom, true),
                Err(_) => (
                    build_rounded_rect_composition_geometry(
                        &comp5,
                        w_dip,
                        h_dip,
                        material.corner_radius_dip,
                    )?,
                    false,
                ),
            }
        } else {
            (
                build_rounded_rect_composition_geometry(
                    &comp5,
                    w_dip,
                    h_dip,
                    material.corner_radius_dip,
                )?,
                false,
            )
        };

        let geometric_clip = comp6
            .CreateGeometricClipWithGeometry(&geometry)
            .map_err(|err| GfxError::Composition {
                api: "ICompositor6::CreateGeometricClipWithGeometry",
                detail: err.to_string(),
            })?;
        let clip: CompositionClip = geometric_clip.cast().map_err(|err| GfxError::Composition {
            api: "CompositionGeometricClip::cast<CompositionClip>",
            detail: err.to_string(),
        })?;
        let root_iv: IVisual = self
            .root_visual
            .cast()
            .map_err(|err| GfxError::Composition {
                api: "ContainerVisual::cast<IVisual>",
                detail: err.to_string(),
            })?;
        root_iv
            .SetClip(&clip)
            .map_err(|err| GfxError::Composition {
                api: "IVisual::SetClip",
                detail: err.to_string(),
            })?;

        self.squircle_clip_active = used_squircle;
        Ok(())
    }
}

fn create_color_brush(comp: &ICompositor, color: Rgba8) -> GfxResult<CompositionBrush> {
    let winrt_color = Color {
        a: color.a,
        r: color.r,
        g: color.g,
        b: color.b,
    };
    let brush: CompositionColorBrush =
        comp.CreateColorBrushWithColor(winrt_color)
            .map_err(|err| GfxError::Composition {
                api: "ICompositor::CreateColorBrushWithColor",
                detail: err.to_string(),
            })?;
    brush.cast().map_err(|err| GfxError::Composition {
        api: "CompositionColorBrush::cast<CompositionBrush>",
        detail: err.to_string(),
    })
}

fn build_rounded_rect_composition_geometry(
    comp5: &ICompositor5,
    width_dip: f32,
    height_dip: f32,
    radius_dip: f32,
) -> GfxResult<CompositionGeometry> {
    let rr = comp5
        .CreateRoundedRectangleGeometry()
        .map_err(|err| GfxError::Composition {
            api: "ICompositor5::CreateRoundedRectangleGeometry",
            detail: err.to_string(),
        })?;
    rr.SetSize(Vector2::new(width_dip, height_dip))
        .map_err(|err| GfxError::Composition {
            api: "CompositionRoundedRectangleGeometry::SetSize",
            detail: err.to_string(),
        })?;
    let clamped_r = radius_dip.clamp(0.0, 0.5 * width_dip.min(height_dip));
    rr.SetCornerRadius(Vector2::new(clamped_r, clamped_r))
        .map_err(|err| GfxError::Composition {
            api: "CompositionRoundedRectangleGeometry::SetCornerRadius",
            detail: err.to_string(),
        })?;
    rr.cast().map_err(|err| GfxError::Composition {
        api: "CompositionRoundedRectangleGeometry::cast<CompositionGeometry>",
        detail: err.to_string(),
    })
}

fn build_squircle_composition_geometry(
    comp5: &ICompositor5,
    ctx: &mut GfxContext,
    rect: RectDip,
    radius_dip: f32,
    smoothing: f32,
) -> GfxResult<CompositionGeometry> {
    let device = ctx.gpu_device().clone();
    let generation = ctx.generation();
    let path = ctx
        .squircles_mut()
        .get_or_build(&device, generation, rect, radius_dip, smoothing)?;
    let d2d_geom: ID2D1Geometry = path.to_interface().map_err(|err| GfxError::Direct2D {
        api: "Path::to_interface<ID2D1Geometry>",
        detail: err.to_string(),
    })?;
    let source = create_d2d_geometry_source_2d(d2d_geom);
    let comp_path = CompositionPath::Create(&source).map_err(|err| GfxError::Composition {
        api: "CompositionPath::Create",
        detail: err.to_string(),
    })?;
    let path_geom = comp5
        .CreatePathGeometryWithPath(&comp_path)
        .map_err(|err| GfxError::Composition {
            api: "ICompositor5::CreatePathGeometryWithPath",
            detail: err.to_string(),
        })?;
    path_geom.cast().map_err(|err| GfxError::Composition {
        api: "CompositionPathGeometry::cast<CompositionGeometry>",
        detail: err.to_string(),
    })
}

// ============================================================================
// Audited COM bridge: `Windows.Graphics.IGeometrySource2D` + `IGeometrySource2DInterop`
// ============================================================================

#[repr(C)]
struct IGeometrySource2DInteropVtbl {
    base: IUnknown_Vtbl,
    get_geometry: unsafe extern "system" fn(*mut c_void, *mut *mut c_void) -> HRESULT,
    try_get_geometry_using_factory:
        unsafe extern "system" fn(*mut c_void, *mut c_void, *mut *mut c_void) -> HRESULT,
}

#[repr(C)]
struct D2DGeometrySource2DObject {
    source_vtable: &'static IGeometrySource2D_Vtbl,
    interop_vtable: &'static IGeometrySource2DInteropVtbl,
    ref_count: AtomicU32,
    geometry: ID2D1Geometry,
}

static SOURCE_VTBL: IGeometrySource2D_Vtbl = IGeometrySource2D_Vtbl {
    base__: windows_core::IInspectable_Vtbl {
        base: IUnknown_Vtbl {
            QueryInterface: source_query_interface,
            AddRef: source_add_ref,
            Release: source_release,
        },
        GetIids: source_get_iids,
        GetRuntimeClassName: source_get_runtime_class_name,
        GetTrustLevel: source_get_trust_level,
    },
};

static INTEROP_VTBL: IGeometrySource2DInteropVtbl = IGeometrySource2DInteropVtbl {
    base: IUnknown_Vtbl {
        QueryInterface: interop_query_interface,
        AddRef: interop_add_ref,
        Release: interop_release,
    },
    get_geometry: interop_get_geometry,
    try_get_geometry_using_factory: interop_try_get_geometry_using_factory,
};

fn create_d2d_geometry_source_2d(geometry: ID2D1Geometry) -> IGeometrySource2D {
    let obj = Box::new(D2DGeometrySource2DObject {
        source_vtable: &SOURCE_VTBL,
        interop_vtable: &INTEROP_VTBL,
        ref_count: AtomicU32::new(1),
        geometry,
    });
    let raw = Box::into_raw(obj).cast::<c_void>();
    // SAFETY: `D2DGeometrySource2DObject` is `#[repr(C)]` with `source_vtable`
    // (`&'static IGeometrySource2D_Vtbl`) at offset 0 and initial refcount 1.
    // Ownership transfers cleanly to the returned `IGeometrySource2D` smart pointer.
    unsafe { IGeometrySource2D::from_raw(raw) }
}

unsafe fn query_interface_impl(
    obj: *mut D2DGeometrySource2DObject,
    iid: *const GUID,
    out: *mut *mut c_void,
) -> HRESULT {
    if out.is_null() {
        return E_POINTER;
    }
    // SAFETY: `out` was verified non-null above.
    unsafe {
        *out = null_mut();
    }
    if iid.is_null() {
        return E_POINTER;
    }
    // SAFETY: `iid` is a valid COM IID pointer supplied by the caller.
    let target = unsafe { *iid };

    if target == IUnknown::IID || target == IInspectable::IID || target == IGeometrySource2D::IID {
        // SAFETY: `obj` points to a live `D2DGeometrySource2DObject`.
        unsafe {
            (*obj).ref_count.fetch_add(1, Ordering::Relaxed);
            *out = obj.cast::<c_void>();
        }
        S_OK
    } else if target == IID_IGEOMETRY_SOURCE_2D_INTEROP {
        // SAFETY: `obj` points to a live `D2DGeometrySource2DObject`; pointer to
        // `interop_vtable` field provides a valid COM `IGeometrySource2DInterop` pointer.
        unsafe {
            (*obj).ref_count.fetch_add(1, Ordering::Relaxed);
            *out = core::ptr::addr_of_mut!((*obj).interop_vtable).cast::<c_void>();
        }
        S_OK
    } else {
        E_NOINTERFACE
    }
}

unsafe fn add_ref_impl(obj: *mut D2DGeometrySource2DObject) -> u32 {
    // SAFETY: `obj` points to a live COM object with refcount >= 1.
    unsafe { (*obj).ref_count.fetch_add(1, Ordering::Relaxed) + 1 }
}

unsafe fn release_impl(obj: *mut D2DGeometrySource2DObject) -> u32 {
    // SAFETY: `obj` points to a live COM object allocated via `Box::into_raw`.
    let prev = unsafe { (*obj).ref_count.fetch_sub(1, Ordering::Release) };
    let remaining = prev.saturating_sub(1);
    if remaining == 0 {
        std::sync::atomic::fence(Ordering::Acquire);
        // SAFETY: Reference count reached zero; this is the final release and
        // drops both `ID2D1Geometry` and the heap allocation exactly once.
        unsafe {
            drop(Box::from_raw(obj));
        }
    }
    remaining
}

unsafe extern "system" fn source_query_interface(
    this: *mut c_void,
    iid: *const GUID,
    out: *mut *mut c_void,
) -> HRESULT {
    catch_ffi_panic(E_NOINTERFACE, || {
        // SAFETY: `this` is the primary `IGeometrySource2D` pointer at offset 0.
        unsafe { query_interface_impl(this.cast(), iid, out) }
    })
}

unsafe extern "system" fn source_add_ref(this: *mut c_void) -> u32 {
    catch_ffi_panic(1, || {
        // SAFETY: `this` is the primary `IGeometrySource2D` pointer at offset 0.
        unsafe { add_ref_impl(this.cast()) }
    })
}

unsafe extern "system" fn source_release(this: *mut c_void) -> u32 {
    catch_ffi_panic(0, || {
        // SAFETY: `this` is the primary `IGeometrySource2D` pointer at offset 0.
        unsafe { release_impl(this.cast()) }
    })
}

unsafe extern "system" fn source_get_iids(
    _this: *mut c_void,
    count: *mut u32,
    iids: *mut *mut GUID,
) -> HRESULT {
    catch_ffi_panic(E_NOTIMPL, || {
        if !count.is_null() {
            // SAFETY: `count` was verified non-null.
            unsafe {
                *count = 0;
            }
        }
        if !iids.is_null() {
            // SAFETY: `iids` was verified non-null.
            unsafe {
                *iids = null_mut();
            }
        }
        S_OK
    })
}

unsafe extern "system" fn source_get_runtime_class_name(
    _this: *mut c_void,
    name: *mut *mut c_void,
) -> HRESULT {
    catch_ffi_panic(E_NOTIMPL, || {
        if !name.is_null() {
            // SAFETY: `name` was verified non-null.
            unsafe {
                *name = null_mut();
            }
        }
        E_NOTIMPL
    })
}

unsafe extern "system" fn source_get_trust_level(_this: *mut c_void, level: *mut i32) -> HRESULT {
    catch_ffi_panic(E_POINTER, || {
        if level.is_null() {
            return E_POINTER;
        }
        // SAFETY: `level` was verified non-null; `0` = `BaseTrust`.
        unsafe {
            *level = 0;
        }
        S_OK
    })
}

unsafe fn object_from_interop(this: *mut c_void) -> *mut D2DGeometrySource2DObject {
    // SAFETY: `this` points to the `interop_vtable` field inside a live
    // `D2DGeometrySource2DObject`, so subtracting its struct offset recovers the base pointer.
    unsafe {
        this.cast::<u8>()
            .sub(offset_of!(D2DGeometrySource2DObject, interop_vtable))
            .cast::<D2DGeometrySource2DObject>()
    }
}

unsafe extern "system" fn interop_query_interface(
    this: *mut c_void,
    iid: *const GUID,
    out: *mut *mut c_void,
) -> HRESULT {
    catch_ffi_panic(E_NOINTERFACE, || {
        // SAFETY: `this` is a valid secondary `IGeometrySource2DInterop` pointer.
        unsafe { query_interface_impl(object_from_interop(this), iid, out) }
    })
}

unsafe extern "system" fn interop_add_ref(this: *mut c_void) -> u32 {
    catch_ffi_panic(1, || {
        // SAFETY: `this` is a valid secondary `IGeometrySource2DInterop` pointer.
        unsafe { add_ref_impl(object_from_interop(this)) }
    })
}

unsafe extern "system" fn interop_release(this: *mut c_void) -> u32 {
    catch_ffi_panic(0, || {
        // SAFETY: `this` is a valid secondary `IGeometrySource2DInterop` pointer.
        unsafe { release_impl(object_from_interop(this)) }
    })
}

unsafe extern "system" fn interop_get_geometry(
    this: *mut c_void,
    value: *mut *mut c_void,
) -> HRESULT {
    catch_ffi_panic(E_POINTER, || {
        if value.is_null() {
            return E_POINTER;
        }
        // SAFETY: `this` points into a live `D2DGeometrySource2DObject`; cloning
        // `ID2D1Geometry` increments its COM refcount and transfers ownership to `*value`.
        unsafe {
            let obj = object_from_interop(this);
            let cloned = (*obj).geometry.clone();
            *value = cloned.into_raw();
        }
        S_OK
    })
}

unsafe extern "system" fn interop_try_get_geometry_using_factory(
    _this: *mut c_void,
    _factory: *mut c_void,
    value: *mut *mut c_void,
) -> HRESULT {
    catch_ffi_panic(E_NOTIMPL, || {
        if !value.is_null() {
            // SAFETY: `value` was verified non-null.
            unsafe {
                *value = null_mut();
            }
        }
        E_NOTIMPL
    })
}
