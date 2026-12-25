//! Typed error hierarchy for `ijad-gfx` (`AGENTS.md` Section 4: zero `.unwrap()`
//! or `.expect()` on runtime paths).

use ijad_core::CoreError;
use ijad_flavour::FlavourError;
use ijad_win32::Win32Error;
use thiserror::Error;

use crate::device::DeviceLostReason;

/// Convenience result alias for `ijad-gfx` operations.
pub type GfxResult<T> = Result<T, GfxError>;

/// Errors surfaced by the graphics, composition, layout, WARP, and accessibility layers.
#[derive(Debug, Error)]
pub enum GfxError {
    /// A surface, bitmap, or render target was requested with zero or overflowing dimensions.
    #[error("invalid surface dimensions: {width}x{height}")]
    InvalidDimension {
        /// Requested width in pixels.
        width: u32,
        /// Requested height in pixels.
        height: u32,
    },

    /// A caller supplied an invalid parameter (NaN, negative size, mismatched buffer length).
    #[error("invalid graphics parameter `{name}`: {reason}")]
    InvalidParameter {
        /// Parameter name.
        name: &'static str,
        /// Diagnostic detail.
        reason: String,
    },

    /// Direct3D / Direct2D / DXGI reported GPU device loss and requires recovery.
    #[error("GPU device lost ({reason:?}, hresult={hresult:?})")]
    DeviceLost {
        /// Classified device-loss reason.
        reason: DeviceLostReason,
        /// Optional raw Win32/DXGI/D2D `HRESULT`.
        hresult: Option<i32>,
    },

    /// GPU device-loss recovery could not recreate a usable hardware or WARP device.
    #[error("GPU device recovery failed after {attempts} attempt(s): {reason}")]
    DeviceRecoveryFailed {
        /// Number of recreation attempts performed.
        attempts: u32,
        /// Failure reason.
        reason: String,
    },

    /// Invalid or mismatched pixel buffer format.
    #[error("invalid bitmap format: {reason}")]
    BitmapFormat {
        /// Diagnostic detail.
        reason: String,
    },

    /// Taffy layout computation or node lookup failure.
    #[error("layout error: {reason}")]
    Layout {
        /// Diagnostic detail.
        reason: String,
    },

    /// PNG encoding, decoding, or golden comparison error.
    #[error("PNG codec error: {reason}")]
    Png {
        /// Diagnostic detail.
        reason: String,
    },

    /// Direct2D / DirectWrite / DXGI / D3D11 API error.
    #[error("Direct2D API `{api}` failed: {detail}")]
    Direct2D {
        /// API or subsystem name.
        api: &'static str,
        /// Formatted OS / COM error detail.
        detail: String,
    },

    /// `Windows.UI.Composition` or DWM backdrop API error.
    #[error("Composition API `{api}` failed: {detail}")]
    Composition {
        /// API or subsystem name.
        api: &'static str,
        /// Formatted OS / COM error detail.
        detail: String,
    },

    /// Native overlay window creation or Win32 call error.
    #[error("overlay window API `{api}` failed: {detail}")]
    Window {
        /// API name.
        api: &'static str,
        /// Formatted OS error detail.
        detail: String,
    },

    /// Forwarded `ijad-win32` error.
    #[error(transparent)]
    Win32(#[from] Win32Error),

    /// Forwarded `ijad-core` error.
    #[error(transparent)]
    Core(#[from] CoreError),

    /// Forwarded `ijad-flavour` error.
    #[error(transparent)]
    Flavour(#[from] FlavourError),

    /// Underlying filesystem I/O error (e.g., golden snapshot read/write).
    #[error(transparent)]
    Io(#[from] std::io::Error),
}
