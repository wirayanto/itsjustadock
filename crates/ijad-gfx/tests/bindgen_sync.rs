//! `windows-bindgen 0.101` committed-bindings generator for `ijad-gfx`.
//!
//! Run `cargo test -p ijad-gfx --test bindgen_sync -- --ignored` whenever the
//! Win32/DWM/D2D/Composition API filter list changes, then inspect and commit
//! the updated `src/bindings.rs` and `src/winrt_bindings.rs`.

use std::path::PathBuf;

const RUSTFMT_CONFIG: &str = "edition=2024,max_width=100,newline_style=Unix,use_field_init_shorthand=true,use_try_shorthand=true";

const WIN32_FILTERS: &[&str] = &[
    // DWM HostBackdrop & VSync
    "DwmSetWindowAttribute",
    "DwmGetWindowAttribute",
    "DwmFlush",
    "DWMWA_USE_HOSTBACKDROPBRUSH",
    // Overlay HWND management, hit-testing, DPI & Z-order
    "SetWindowPos",
    "ShowWindow",
    "GetWindowLongW",
    "SetWindowLongW",
    "GetClientRect",
    "GetWindowRect",
    "ScreenToClient",
    "GetDpiForWindow",
    "WS_POPUP",
    "WS_EX_NOREDIRECTIONBITMAP",
    "WS_EX_TOOLWINDOW",
    "WS_EX_NOACTIVATE",
    "WS_EX_TOPMOST",
    "WS_EX_TRANSPARENT",
    "GWL_EXSTYLE",
    "WM_NCHITTEST",
    "WM_GETOBJECT",
    "WM_DPICHANGED",
    "WM_SETFOCUS",
    "WM_KILLFOCUS",
    "WM_WINDOWPOSCHANGING",
    "HTCLIENT",
    "HTTRANSPARENT",
    "SW_SHOWNOACTIVATE",
    "SW_HIDE",
    "SWP_NOACTIVATE",
    "SWP_NOZORDER",
    "SWP_NOMOVE",
    "SWP_NOSIZE",
    "HWND_TOPMOST",
    "HWND_BOTTOM",
    "HWND_NOTOPMOST",
    "WINDOWPOS",
    // Device-loss & COM HRESULT constants
    "DXGI_ERROR_DEVICE_REMOVED",
    "DXGI_ERROR_DEVICE_RESET",
    "DXGI_ERROR_DEVICE_HUNG",
    "DXGI_ERROR_DRIVER_INTERNAL_ERROR",
    "D2DERR_RECREATE_TARGET",
    "E_INVALIDARG",
    "E_FAIL",
    "E_POINTER",
];

const COM_WINRT_FILTERS: &[&str] = &[
    // Direct2D text antialiasing (GRAYSCALE mandatory on transparent surfaces) & geometry interop
    "ID2D1DeviceContext::GetDevice",
    "ID2D1RenderTarget::SetTextAntialiasMode",
    "ID2D1RenderTarget::GetTextAntialiasMode",
    "ID2D1RenderTarget::SetDpi",
    "ID2D1RenderTarget::GetDpi",
    "D2D1_TEXT_ANTIALIAS_MODE",
    "D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE",
    "ID2D1Geometry",
    "ID2D1Factory",
    // Windows.UI.Composition (Dual-layer HostBackdrop + Squircle GeometricClip + DrawingSurface)
    "Windows.UI.Composition.Compositor",
    "Windows.UI.Composition.ICompositor::CreateContainerVisual",
    "Windows.UI.Composition.ICompositor::CreateSpriteVisual",
    "Windows.UI.Composition.ICompositor::CreateColorBrushWithColor",
    "Windows.UI.Composition.ICompositor::CreateSurfaceBrushWithSurface",
    "Windows.UI.Composition.ICompositor3::CreateHostBackdropBrush",
    "Windows.UI.Composition.ICompositor5::CreateRoundedRectangleGeometry",
    "Windows.UI.Composition.ICompositor5::CreatePathGeometryWithPath",
    "Windows.UI.Composition.ICompositor6::CreateGeometricClipWithGeometry",
    "Windows.UI.Composition.ICompositionColorBrush",
    "Windows.UI.Composition.ICompositionSurfaceBrush",
    "Windows.UI.Composition.ICompositionGraphicsDevice",
    "Windows.UI.Composition.ICompositionPathFactory",
    "Windows.UI.Composition.ICompositionRoundedRectangleGeometry",
    "Windows.UI.Composition.ICompositionGeometricClip",
    "Windows.UI.Composition.IContainerVisual",
    "Windows.UI.Composition.ISpriteVisual",
    "Windows.UI.Composition.IVisual",
    "Windows.UI.Composition.IVisual2",
    "Windows.UI.Composition.IVisualCollection",
    "Windows.UI.Composition.ICompositionTarget",
    "Windows.UI.Composition.CompositionTarget",
    "Windows.UI.Composition.Desktop.DesktopWindowTarget",
    "Windows.UI.Composition.Desktop.IDesktopWindowTarget",
    "Windows.UI.Composition.CompositionBorderMode",
    "Windows.UI.Composition.CompositionStretch",
    "Windows.UI.Composition.CompositionPath",
    "Windows.UI.Composition.CompositionPathGeometry",
    "Windows.UI.Composition.CompositionRoundedRectangleGeometry",
    "Windows.UI.Composition.CompositionGeometricClip",
    "Windows.UI.Composition.CompositionBackdropBrush",
    "Windows.UI.Composition.CompositionBrush",
    "Windows.UI.Composition.CompositionClip",
    "Windows.UI.Composition.CompositionGeometry",
    "Windows.UI.Composition.ICompositionSurface",
    "Windows.UI.Color",
    "Windows.Foundation.Size",
    "Windows.Graphics.IGeometrySource2D",
    "Windows.Graphics.DirectX.DirectXPixelFormat",
    "Windows.Graphics.DirectX.DirectXAlphaMode",
    // Native COM interop for Composition targets & drawing surfaces
    "ICompositorDesktopInterop",
    "ICompositorInterop",
    "ICompositionGraphicsDeviceInterop",
    "ICompositionDrawingSurfaceInterop",
];

fn manifest_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

#[test]
#[ignore = "run explicitly to regenerate committed windows-bindgen source files"]
fn regenerate_committed_bindings() {
    let src_dir = manifest_dir().join("src");

    windows_bindgen::builder()
        .sys()
        .filters(WIN32_FILTERS)
        .rustfmt(RUSTFMT_CONFIG)
        .output(src_dir.join("bindings.rs"))
        .write();

    windows_bindgen::builder()
        .filters(COM_WINRT_FILTERS)
        .rustfmt(RUSTFMT_CONFIG)
        .output(src_dir.join("winrt_bindings.rs"))
        .write();
}
