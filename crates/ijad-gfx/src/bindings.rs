windows_link::link!("dwmapi.dll" "system" fn DwmFlush() -> HRESULT);
windows_link::link!("dwmapi.dll" "system" fn DwmGetWindowAttribute(hwnd : HWND, dwattribute : DWORD, pvattribute : PVOID, cbattribute : DWORD) -> HRESULT);
windows_link::link!("dwmapi.dll" "system" fn DwmSetWindowAttribute(hwnd : HWND, dwattribute : DWORD, pvattribute : LPCVOID, cbattribute : DWORD) -> HRESULT);
windows_link::link!("user32.dll" "system" fn GetClientRect(hwnd : HWND, lprect : LPRECT) -> BOOL);
windows_link::link!("user32.dll" "system" fn GetDpiForWindow(hwnd : HWND) -> UINT);
windows_link::link!("user32.dll" "system" fn GetWindowLongW(hwnd : HWND, nindex : i32) -> LONG);
windows_link::link!("user32.dll" "system" fn GetWindowRect(hwnd : HWND, lprect : LPRECT) -> BOOL);
windows_link::link!("user32.dll" "system" fn ScreenToClient(hwnd : HWND, lppoint : LPPOINT) -> BOOL);
windows_link::link!("user32.dll" "system" fn SetWindowLongW(hwnd : HWND, nindex : i32, dwnewlong : LONG) -> LONG);
windows_link::link!("user32.dll" "system" fn SetWindowPos(hwnd : HWND, hwndinsertafter : HWND, x : i32, y : i32, cx : i32, cy : i32, uflags : UINT) -> BOOL);
windows_link::link!("user32.dll" "system" fn ShowWindow(hwnd : HWND, ncmdshow : i32) -> BOOL);
pub type BOOL = i32;
pub const D2DERR_RECREATE_TARGET: HRESULT = 0x8899000C_u32 as _;
pub const DWMWA_USE_HOSTBACKDROPBRUSH: DWMWINDOWATTRIBUTE = 17;
pub type DWMWINDOWATTRIBUTE = i32;
pub type DWORD = u32;
pub const DXGI_ERROR_DEVICE_HUNG: HRESULT = 0x887A0006_u32 as _;
pub const DXGI_ERROR_DEVICE_REMOVED: HRESULT = 0x887A0005_u32 as _;
pub const DXGI_ERROR_DEVICE_RESET: HRESULT = 0x887A0007_u32 as _;
pub const DXGI_ERROR_DRIVER_INTERNAL_ERROR: HRESULT = 0x887A0020_u32 as _;
pub const E_FAIL: HRESULT = 0x80004005_u32 as _;
pub const E_INVALIDARG: HRESULT = 0x80070057_u32 as _;
pub const E_POINTER: HRESULT = 0x80004003_u32 as _;
pub const GWL_EXSTYLE: i32 = -20;
pub type HRESULT = i32;
pub const HTCLIENT: i32 = 1;
pub const HTTRANSPARENT: i32 = -1;
pub type HWND = *mut HWND__;
pub const HWND_BOTTOM: HWND = 1 as _;
pub const HWND_NOTOPMOST: HWND = -2 as _;
pub const HWND_TOPMOST: HWND = -1 as _;
#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct HWND__ {
    pub unused: i32,
}
pub type LONG = i32;
pub type LPCVOID = *const core::ffi::c_void;
pub type LPPOINT = *mut POINT;
pub type LPRECT = *mut RECT;
#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct POINT {
    pub x: LONG,
    pub y: LONG,
}
pub type PVOID = *mut core::ffi::c_void;
#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct RECT {
    pub left: LONG,
    pub top: LONG,
    pub right: LONG,
    pub bottom: LONG,
}
pub const SWP_NOACTIVATE: i32 = 16;
pub const SWP_NOMOVE: i32 = 2;
pub const SWP_NOSIZE: i32 = 1;
pub const SWP_NOZORDER: i32 = 4;
pub const SW_HIDE: i32 = 0;
pub const SW_SHOWNOACTIVATE: i32 = 4;
pub type UINT = u32;
#[repr(C)]
#[derive(Clone, Copy)]
pub struct WINDOWPOS {
    pub hwnd: HWND,
    pub hwndInsertAfter: HWND,
    pub x: i32,
    pub y: i32,
    pub cx: i32,
    pub cy: i32,
    pub flags: UINT,
}
impl Default for WINDOWPOS {
    fn default() -> Self {
        unsafe { core::mem::zeroed() }
    }
}
pub const WM_DPICHANGED: i32 = 736;
pub const WM_GETOBJECT: i32 = 61;
pub const WM_KILLFOCUS: i32 = 8;
pub const WM_NCHITTEST: i32 = 132;
pub const WM_SETFOCUS: i32 = 7;
pub const WM_WINDOWPOSCHANGING: i32 = 70;
pub const WS_EX_NOACTIVATE: i32 = 134217728;
pub const WS_EX_NOREDIRECTIONBITMAP: i32 = 2097152;
pub const WS_EX_TOOLWINDOW: i32 = 128;
pub const WS_EX_TOPMOST: i32 = 8;
pub const WS_EX_TRANSPARENT: i32 = 32;
pub const WS_POPUP: u32 = 2147483648;
