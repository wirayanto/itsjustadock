//! Cross-platform GPU `GenerationId` tagging and device-loss recovery state machine
//! (`TECHNICAL_DESIGN.md` Section 4.4).
//!
//! Every GPU-resident resource (Direct2D device context, cached `ID2D1Bitmap1`
//! textures, cached G2 Squircle `ID2D1PathGeometry` paths, and `CompositionGraphicsDevice`
//! bindings) records the [`GenerationId`] under which it was allocated. When
//! DXGI/Direct2D signals device loss (`DXGI_ERROR_DEVICE_REMOVED`, `RESET`,
//! `HUNG`, `DRIVER_INTERNAL_ERROR`, or `D2DERR_RECREATE_TARGET`), the engine
//! purges stale VRAM caches, rebuilds the device (falling back to WARP if
//! hardware creation fails transiently), and advances [`GenerationId`].

use std::fmt;

/// Raw `DXGI_ERROR_DEVICE_REMOVED` HRESULT (`0x887A0005`).
pub const HRESULT_DXGI_DEVICE_REMOVED: i32 = 0x887A_0005_u32 as i32;
/// Raw `DXGI_ERROR_DEVICE_HUNG` HRESULT (`0x887A0006`).
pub const HRESULT_DXGI_DEVICE_HUNG: i32 = 0x887A_0006_u32 as i32;
/// Raw `DXGI_ERROR_DEVICE_RESET` HRESULT (`0x887A0007`).
pub const HRESULT_DXGI_DEVICE_RESET: i32 = 0x887A_0007_u32 as i32;
/// Raw `DXGI_ERROR_DRIVER_INTERNAL_ERROR` HRESULT (`0x887A0020`).
pub const HRESULT_DXGI_DRIVER_INTERNAL_ERROR: i32 = 0x887A_0020_u32 as i32;
/// Raw `D2DERR_RECREATE_TARGET` HRESULT (`0x8899000C`).
pub const HRESULT_D2DERR_RECREATE_TARGET: i32 = 0x8899_000C_u32 as i32;

/// Monotonic GPU device generation counter (`1, 2, 3, ...`).
///
/// A cached GPU resource whose generation differs from the active context's
/// generation is guaranteed stale and must be dropped/re-uploaded.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct GenerationId(u64);

impl GenerationId {
    /// Initial generation assigned when a [`GfxContext`](crate::device::DeviceRecoveryState)
    /// creates its first device (`1`).
    pub const INITIAL: Self = Self(1);

    /// Creates a `GenerationId` from a raw `u64`, clamping `0` to `1` so
    /// valid generations are always strictly positive.
    #[must_use]
    pub const fn new(raw: u64) -> Self {
        if raw == 0 { Self::INITIAL } else { Self(raw) }
    }

    /// Returns the raw numeric generation value.
    #[must_use]
    pub const fn raw(self) -> u64 {
        self.0
    }

    /// Returns the next strictly greater monotonic generation ID.
    #[must_use]
    pub const fn next(self) -> Self {
        let next = self.0.saturating_add(1);
        if next == 0 { Self::INITIAL } else { Self(next) }
    }
}

impl Default for GenerationId {
    fn default() -> Self {
        Self::INITIAL
    }
}

impl fmt::Display for GenerationId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "gen#{}", self.0)
    }
}

/// Active Direct3D/Direct2D execution backend.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum GpuBackendKind {
    /// Hardware Direct3D 11 adapter (`D3D_DRIVER_TYPE_HARDWARE`).
    Hardware,
    /// Software WARP rasterizer (`D3D_DRIVER_TYPE_WARP`), used for headless CI
    /// golden snapshots and transient hardware-creation fallback.
    Warp,
}

/// Classified reason why a graphics device required recreation.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum DeviceLostReason {
    /// `DXGI_ERROR_DEVICE_REMOVED` (e.g., GPU driver update or eGPU unplug).
    DeviceRemoved,
    /// `DXGI_ERROR_DEVICE_RESET` (TDR timeout recovery).
    DeviceReset,
    /// `DXGI_ERROR_DEVICE_HUNG` (GPU command buffer hang).
    DeviceHung,
    /// `DXGI_ERROR_DRIVER_INTERNAL_ERROR`.
    DriverInternalError,
    /// `D2DERR_RECREATE_TARGET` (Direct2D target invalidation).
    RecreateTarget,
    /// Synthetic device-loss trigger used by deterministic CI recovery tests.
    Simulated,
}

impl DeviceLostReason {
    /// Classifies a raw Win32/DXGI/Direct2D `HRESULT` into a [`DeviceLostReason`],
    /// returning `None` for non-device-loss status codes.
    #[must_use]
    pub const fn from_hresult(hr: i32) -> Option<Self> {
        match hr {
            HRESULT_DXGI_DEVICE_REMOVED => Some(Self::DeviceRemoved),
            HRESULT_DXGI_DEVICE_RESET => Some(Self::DeviceReset),
            HRESULT_DXGI_DEVICE_HUNG => Some(Self::DeviceHung),
            HRESULT_DXGI_DRIVER_INTERNAL_ERROR => Some(Self::DriverInternalError),
            HRESULT_D2DERR_RECREATE_TARGET => Some(Self::RecreateTarget),
            _ => None,
        }
    }

    /// Returns `true` if `hr` represents any DXGI/Direct2D device-loss error.
    #[must_use]
    pub const fn is_device_lost_hresult(hr: i32) -> bool {
        Self::from_hresult(hr).is_some()
    }
}

/// Summary telemetry emitted whenever GPU device-loss recovery completes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RecoveryReport {
    /// Generation active immediately prior to device loss.
    pub previous_generation: GenerationId,
    /// Newly assigned monotonic generation after device recreation.
    pub new_generation: GenerationId,
    /// Cause of the recovery cycle.
    pub reason: DeviceLostReason,
    /// Active backend after recovery (`Hardware` or `Warp`).
    pub backend: GpuBackendKind,
    /// `true` if hardware device recreation failed and recovery fell back to WARP.
    pub fell_back_to_warp: bool,
    /// Number of Tier-2 VRAM bitmaps purged during recovery.
    pub purged_gpu_bitmaps: usize,
    /// Number of cached Direct2D path geometries purged during recovery.
    pub purged_geometries: usize,
    /// Recovery wall-clock duration in microseconds (target `< 100_000 us`).
    pub elapsed_us: u64,
}

/// Cross-platform state machine tracking active GPU [`GenerationId`], backend
/// preference, and historical device-loss recoveries.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeviceRecoveryState {
    generation: GenerationId,
    backend: GpuBackendKind,
    recovery_count: u64,
    last_recovery: Option<RecoveryReport>,
}

impl DeviceRecoveryState {
    /// Initializes recovery state at [`GenerationId::INITIAL`] for `backend`.
    #[must_use]
    pub const fn new(backend: GpuBackendKind) -> Self {
        Self {
            generation: GenerationId::INITIAL,
            backend,
            recovery_count: 0,
            last_recovery: None,
        }
    }

    /// Returns the currently active monotonic [`GenerationId`].
    #[must_use]
    pub const fn generation(&self) -> GenerationId {
        self.generation
    }

    /// Returns the currently active [`GpuBackendKind`].
    #[must_use]
    pub const fn backend(&self) -> GpuBackendKind {
        self.backend
    }

    /// Returns the total number of completed device-loss recoveries.
    #[must_use]
    pub const fn recovery_count(&self) -> u64 {
        self.recovery_count
    }

    /// Returns the most recent [`RecoveryReport`], if any recovery has occurred.
    #[must_use]
    pub const fn last_recovery(&self) -> Option<RecoveryReport> {
        self.last_recovery
    }

    /// Returns `true` if a GPU resource tagged with `resource_generation` is
    /// still valid for the current device.
    #[must_use]
    pub const fn is_resource_current(&self, resource_generation: GenerationId) -> bool {
        resource_generation.raw() == self.generation.raw()
    }

    /// Advances the generation after a successful device recreation and records
    /// diagnostic metrics in a [`RecoveryReport`].
    pub fn record_recovery(
        &mut self,
        reason: DeviceLostReason,
        new_backend: GpuBackendKind,
        fell_back_to_warp: bool,
        purged_gpu_bitmaps: usize,
        purged_geometries: usize,
        elapsed_us: u64,
    ) -> RecoveryReport {
        let previous_generation = self.generation;
        let new_generation = previous_generation.next();
        self.generation = new_generation;
        self.backend = new_backend;
        self.recovery_count = self.recovery_count.saturating_add(1);

        let report = RecoveryReport {
            previous_generation,
            new_generation,
            reason,
            backend: new_backend,
            fell_back_to_warp,
            purged_gpu_bitmaps,
            purged_geometries,
            elapsed_us,
        };
        self.last_recovery = Some(report);
        report
    }
}
