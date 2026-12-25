//! GPU device generation tracking, device-loss classification, and Windows
//! Direct3D/Direct2D [`GfxContext`] recovery coordinator.

#[cfg(windows)]
mod context;
mod generation;

#[cfg(windows)]
pub use context::GfxContext;
pub use generation::{
    DeviceLostReason, DeviceRecoveryState, GenerationId, GpuBackendKind,
    HRESULT_D2DERR_RECREATE_TARGET, HRESULT_DXGI_DEVICE_HUNG, HRESULT_DXGI_DEVICE_REMOVED,
    HRESULT_DXGI_DEVICE_RESET, HRESULT_DXGI_DRIVER_INTERNAL_ERROR, RecoveryReport,
};
