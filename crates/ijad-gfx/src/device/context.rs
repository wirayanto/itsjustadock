//! Windows Direct3D11/Direct2D [`GfxContext`] owning `windows_canvas::GpuDevice`,
//! 2-tier LRU bitmap cache, Squircle geometry cache, and deterministic
//! `GenerationId` GPU device-loss recovery (`TECHNICAL_DESIGN.md` Section 4.4).

#![cfg(windows)]

use std::time::Instant;

use windows_canvas::{Bitmap, GpuDevice};

use crate::cache::{
    BitmapCacheKey, CpuBitmap, DEFAULT_CPU_CACHE_MAX_BYTES, DEFAULT_CPU_CACHE_MAX_ENTRIES,
    DEFAULT_GPU_CACHE_MAX_BYTES, DEFAULT_GPU_CACHE_MAX_ENTRIES, TwoTierBitmapCache,
};
use crate::d2d::SquircleGeometryCache;
use crate::device::generation::{
    DeviceLostReason, DeviceRecoveryState, GenerationId, GpuBackendKind, RecoveryReport,
};
use crate::error::{GfxError, GfxResult};

/// Shared Direct3D 11 / Direct2D 1 graphics device context with automatic
/// WARP fallback and monotonic [`GenerationId`] device-loss recovery.
pub struct GfxContext {
    gpu_device: GpuDevice,
    preferred_backend: GpuBackendKind,
    recovery_state: DeviceRecoveryState,
    bitmaps: TwoTierBitmapCache<Bitmap>,
    squircles: SquircleGeometryCache,
}

impl GfxContext {
    /// Creates a hardware-accelerated context, falling back automatically to
    /// WARP if no hardware Direct3D 11 adapter is available.
    pub fn new_hardware_or_warp() -> GfxResult<Self> {
        let (gpu_device, active_backend) = match GpuDevice::new() {
            Ok(device) => (device, GpuBackendKind::Hardware),
            Err(_) => {
                let warp = GpuDevice::new_warp().map_err(|err| GfxError::Direct2D {
                    api: "GpuDevice::new_warp",
                    detail: err.to_string(),
                })?;
                (warp, GpuBackendKind::Warp)
            }
        };

        Ok(Self::from_device(
            gpu_device,
            GpuBackendKind::Hardware,
            active_backend,
        ))
    }

    /// Creates a deterministic software-rendered Direct2D **WARP** context for
    /// headless CI golden visual verification and software fallback.
    pub fn new_warp() -> GfxResult<Self> {
        let gpu_device = GpuDevice::new_warp().map_err(|err| GfxError::Direct2D {
            api: "GpuDevice::new_warp",
            detail: err.to_string(),
        })?;
        Ok(Self::from_device(
            gpu_device,
            GpuBackendKind::Warp,
            GpuBackendKind::Warp,
        ))
    }

    fn from_device(
        gpu_device: GpuDevice,
        preferred_backend: GpuBackendKind,
        active_backend: GpuBackendKind,
    ) -> Self {
        let recovery_state = DeviceRecoveryState::new(active_backend);
        let initial_gen = recovery_state.generation();
        Self {
            gpu_device,
            preferred_backend,
            recovery_state,
            bitmaps: TwoTierBitmapCache::new(
                initial_gen,
                DEFAULT_CPU_CACHE_MAX_ENTRIES,
                DEFAULT_CPU_CACHE_MAX_BYTES,
                DEFAULT_GPU_CACHE_MAX_ENTRIES,
                DEFAULT_GPU_CACHE_MAX_BYTES,
            ),
            squircles: SquircleGeometryCache::new(
                initial_gen,
                crate::d2d::DEFAULT_SQUIRCLE_CACHE_ENTRIES,
            ),
        }
    }

    /// Returns the currently active monotonic GPU [`GenerationId`].
    #[must_use]
    pub const fn generation(&self) -> GenerationId {
        self.recovery_state.generation()
    }

    /// Returns the active [`GpuBackendKind`] (`Hardware` or `Warp`).
    #[must_use]
    pub const fn backend(&self) -> GpuBackendKind {
        self.recovery_state.backend()
    }

    /// Returns the recovery state machine snapshot.
    #[must_use]
    pub const fn recovery_state(&self) -> &DeviceRecoveryState {
        &self.recovery_state
    }

    /// Returns the underlying `windows_canvas::GpuDevice`.
    #[must_use]
    pub const fn gpu_device(&self) -> &GpuDevice {
        &self.gpu_device
    }

    /// Seeds or updates a decoded 32-bit premultiplied BGRA bitmap in Tier-1 CPU RAM cache.
    pub fn seed_cpu_bitmap(&mut self, key: BitmapCacheKey, bitmap: CpuBitmap) -> bool {
        self.bitmaps.insert_cpu(key, bitmap)
    }

    /// Returns read-only access to the 2-tier LRU bitmap cache.
    #[must_use]
    pub const fn bitmaps(&self) -> &TwoTierBitmapCache<Bitmap> {
        &self.bitmaps
    }

    /// Returns mutable access to the 2-tier LRU bitmap cache.
    pub fn bitmaps_mut(&mut self) -> &mut TwoTierBitmapCache<Bitmap> {
        &mut self.bitmaps
    }

    /// Returns read-only access to the Squircle Direct2D geometry cache.
    #[must_use]
    pub const fn squircles(&self) -> &SquircleGeometryCache {
        &self.squircles
    }

    /// Returns mutable access to the Squircle Direct2D geometry cache.
    pub fn squircles_mut(&mut self) -> &mut SquircleGeometryCache {
        &mut self.squircles
    }

    /// Recovers from GPU device loss (`DXGI_ERROR_DEVICE_REMOVED` / `RESET` / `HUNG` /
    /// `D2DERR_RECREATE_TARGET`):
    ///
    /// 1. Recreates `GpuDevice` (falling back to WARP if hardware creation fails transiently).
    /// 2. Advances the monotonic [`GenerationId`].
    /// 3. Purges all Tier-2 VRAM bitmaps and cached Direct2D Squircle geometries while
    ///    preserving Tier-1 CPU RAM bitmaps for instant re-upload.
    pub fn recover_from_device_loss(
        &mut self,
        reason: DeviceLostReason,
    ) -> GfxResult<RecoveryReport> {
        let start = Instant::now();
        let mut attempts = 0u32;

        let (replacement, active_backend, fell_back_to_warp) = match self.preferred_backend {
            GpuBackendKind::Warp => {
                attempts += 1;
                let warp = GpuDevice::new_warp().map_err(|err| GfxError::DeviceRecoveryFailed {
                    attempts,
                    reason: err.to_string(),
                })?;
                (warp, GpuBackendKind::Warp, false)
            }
            GpuBackendKind::Hardware => {
                attempts += 1;
                match GpuDevice::new() {
                    Ok(hw) => (hw, GpuBackendKind::Hardware, false),
                    Err(hw_err) => {
                        attempts += 1;
                        let warp = GpuDevice::new_warp().map_err(|warp_err| {
                            GfxError::DeviceRecoveryFailed {
                                attempts,
                                reason: format!(
                                    "hardware failed ({hw_err}); WARP fallback failed ({warp_err})"
                                ),
                            }
                        })?;
                        (warp, GpuBackendKind::Warp, true)
                    }
                }
            }
        };

        let next_gen = self.recovery_state.generation().next();
        let purged_gpu_bitmaps = self.bitmaps.on_device_lost(next_gen);
        let purged_geometries = self.squircles.sync_generation(next_gen);
        self.gpu_device = replacement;

        let elapsed_us = start.elapsed().as_micros().min(u128::from(u64::MAX)) as u64;
        let report = self.recovery_state.record_recovery(
            reason,
            active_backend,
            fell_back_to_warp,
            purged_gpu_bitmaps,
            purged_geometries,
            elapsed_us,
        );
        debug_assert_eq!(report.new_generation, next_gen);
        Ok(report)
    }

    /// Triggers a deterministic simulated GPU device-loss recovery cycle for CI tests.
    pub fn simulate_device_loss(&mut self) -> GfxResult<RecoveryReport> {
        self.recover_from_device_loss(DeviceLostReason::Simulated)
    }
}
