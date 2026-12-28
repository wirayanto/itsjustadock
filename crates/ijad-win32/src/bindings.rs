windows_link::link!("user32.dll" "system" fn AppendMenuW(hmenu : HMENU, uflags : UINT, uidnewitem : UINT_PTR, lpnewitem : PCWSTR) -> BOOL);
windows_link::link!("kernel32.dll" "system" fn CancelIoEx(hfile : HANDLE, lpoverlapped : LPOVERLAPPED) -> BOOL);
windows_link::link!("kernel32.dll" "system" fn CloseHandle(hobject : HANDLE) -> BOOL);
windows_link::link!("kernel32.dll" "system" fn ConnectNamedPipe(hnamedpipe : HANDLE, lpoverlapped : LPOVERLAPPED) -> BOOL);
windows_link::link!("advapi32.dll" "system" fn ConvertSidToStringSidW(sid : PSID, stringsid : *mut PWSTR) -> BOOL);
windows_link::link!("advapi32.dll" "system" fn ConvertStringSecurityDescriptorToSecurityDescriptorW(stringsecuritydescriptor : PCWSTR, stringsdrevision : DWORD, securitydescriptor : *mut PSECURITY_DESCRIPTOR, securitydescriptorsize : PULONG) -> BOOL);
windows_link::link!("kernel32.dll" "system" fn CreateEventW(lpeventattributes : LPSECURITY_ATTRIBUTES, bmanualreset : BOOL, binitialstate : BOOL, lpname : PCWSTR) -> HANDLE);
windows_link::link!("kernel32.dll" "system" fn CreateFileW(lpfilename : PCWSTR, dwdesiredaccess : DWORD, dwsharemode : DWORD, lpsecurityattributes : LPSECURITY_ATTRIBUTES, dwcreationdisposition : DWORD, dwflagsandattributes : DWORD, htemplatefile : HANDLE) -> HANDLE);
windows_link::link!("kernel32.dll" "system" fn CreateMutexW(lpmutexattributes : LPSECURITY_ATTRIBUTES, binitialowner : BOOL, lpname : PCWSTR) -> HANDLE);
windows_link::link!("kernel32.dll" "system" fn CreateNamedPipeW(lpname : PCWSTR, dwopenmode : DWORD, dwpipemode : DWORD, nmaxinstances : DWORD, noutbuffersize : DWORD, ninbuffersize : DWORD, ndefaulttimeout : DWORD, lpsecurityattributes : LPSECURITY_ATTRIBUTES) -> HANDLE);
windows_link::link!("user32.dll" "system" fn CreatePopupMenu() -> HMENU);
windows_link::link!("user32.dll" "system" fn CreateWindowExW(dwexstyle : DWORD, lpclassname : PCWSTR, lpwindowname : PCWSTR, dwstyle : DWORD, x : i32, y : i32, nwidth : i32, nheight : i32, hwndparent : HWND, hmenu : HMENU, hinstance : HINSTANCE, lpparam : LPVOID) -> HWND);
windows_link::link!("user32.dll" "system" fn DefWindowProcW(hwnd : HWND, msg : UINT, wparam : WPARAM, lparam : LPARAM) -> LRESULT);
windows_link::link!("user32.dll" "system" fn DestroyIcon(hicon : HICON) -> BOOL);
windows_link::link!("user32.dll" "system" fn DestroyMenu(hmenu : HMENU) -> BOOL);
windows_link::link!("user32.dll" "system" fn DestroyWindow(hwnd : HWND) -> BOOL);
windows_link::link!("kernel32.dll" "system" fn DisconnectNamedPipe(hnamedpipe : HANDLE) -> BOOL);
windows_link::link!("user32.dll" "system" fn DispatchMessageW(lpmsg : *const MSG) -> LRESULT);
windows_link::link!("user32.dll" "system" fn DisplayConfigGetDeviceInfo(requestpacket : *mut DISPLAYCONFIG_DEVICE_INFO_HEADER) -> LONG);
windows_link::link!("dwmapi.dll" "system" fn DwmGetWindowAttribute(hwnd : HWND, dwattribute : DWORD, pvattribute : PVOID, cbattribute : DWORD) -> HRESULT);
windows_link::link!("user32.dll" "system" fn EnumDisplayMonitors(hdc : HDC, lprcclip : LPCRECT, lpfnenum : MONITORENUMPROC, dwdata : LPARAM) -> BOOL);
windows_link::link!("user32.dll" "system" fn EnumWindows(lpenumfunc : WNDENUMPROC, lparam : LPARAM) -> BOOL);
windows_link::link!("kernel32.dll" "system" fn FlushFileBuffers(hfile : HANDLE) -> BOOL);
windows_link::link!("user32.dll" "system" fn GetAwarenessFromDpiAwarenessContext(value : DPI_AWARENESS_CONTEXT) -> DPI_AWARENESS);
windows_link::link!("user32.dll" "system" fn GetClassNameW(hwnd : HWND, lpclassname : PWSTR, nmaxcount : i32) -> i32);
windows_link::link!("kernel32.dll" "system" fn GetCurrentPackageFullName(packagefullnamelength : *mut UINT32, packagefullname : PWSTR) -> LONG);
windows_link::link!("kernel32.dll" "system" fn GetCurrentProcess() -> HANDLE);
windows_link::link!("kernel32.dll" "system" fn GetCurrentThreadId() -> DWORD);
windows_link::link!("user32.dll" "system" fn GetCursorPos(lppoint : LPPOINT) -> BOOL);
windows_link::link!("user32.dll" "system" fn GetDisplayConfigBufferSizes(flags : UINT32, numpatharrayelements : *mut UINT32, nummodeinfoarrayelements : *mut UINT32) -> LONG);
windows_link::link!("api-ms-win-shcore-scaling-l1-1-1.dll" "system" fn GetDpiForMonitor(hmonitor : HMONITOR, dpitype : MONITOR_DPI_TYPE, dpix : *mut UINT, dpiy : *mut UINT) -> HRESULT);
windows_link::link!("user32.dll" "system" fn GetDpiForSystem() -> UINT);
windows_link::link!("user32.dll" "system" fn GetDpiForWindow(hwnd : HWND) -> UINT);
windows_link::link!("user32.dll" "system" fn GetForegroundWindow() -> HWND);
windows_link::link!("kernel32.dll" "system" fn GetLastError() -> DWORD);
windows_link::link!("user32.dll" "system" fn GetMessageW(lpmsg : LPMSG, hwnd : HWND, wmsgfiltermin : UINT, wmsgfiltermax : UINT) -> BOOL);
windows_link::link!("kernel32.dll" "system" fn GetModuleHandleW(lpmodulename : PCWSTR) -> HMODULE);
windows_link::link!("user32.dll" "system" fn GetMonitorInfoW(hmonitor : HMONITOR, lpmi : LPMONITORINFO) -> BOOL);
windows_link::link!("kernel32.dll" "system" fn GetNamedPipeClientProcessId(pipe : HANDLE, clientprocessid : PULONG) -> BOOL);
windows_link::link!("kernel32.dll" "system" fn GetOverlappedResult(hfile : HANDLE, lpoverlapped : LPOVERLAPPED, lpnumberofbytestransferred : LPDWORD, bwait : BOOL) -> BOOL);
windows_link::link!("kernel32.dll" "system" fn GetProcessHandleCount(hprocess : HANDLE, pdwhandlecount : PDWORD) -> BOOL);
windows_link::link!("user32.dll" "system" fn GetSysColor(nindex : i32) -> DWORD);
windows_link::link!("kernel32.dll" "system" fn GetSystemPowerStatus(lpsystempowerstatus : LPSYSTEM_POWER_STATUS) -> BOOL);
windows_link::link!("user32.dll" "system" fn GetThreadDpiAwarenessContext() -> DPI_AWARENESS_CONTEXT);
windows_link::link!("advapi32.dll" "system" fn GetTokenInformation(tokenhandle : HANDLE, tokeninformationclass : TOKEN_INFORMATION_CLASS, tokeninformation : LPVOID, tokeninformationlength : DWORD, returnlength : PDWORD) -> BOOL);
windows_link::link!("kernel32.dll" "system" fn GetUserDefaultLocaleName(lplocalename : PWSTR, cchlocalename : i32) -> i32);
#[cfg(target_arch = "x86")]
windows_link::link!("user32.dll" "system" "GetWindowLongW" fn GetWindowLongPtrW(hwnd : HWND, nindex : i32) -> LONG);
#[cfg(any(
    target_arch = "aarch64",
    target_arch = "arm64ec",
    target_arch = "x86_64"
))]
windows_link::link!("user32.dll" "system" fn GetWindowLongPtrW(hwnd : HWND, nindex : i32) -> LONG_PTR);
windows_link::link!("user32.dll" "system" fn GetWindowLongW(hwnd : HWND, nindex : i32) -> LONG);
windows_link::link!("user32.dll" "system" fn GetWindowRect(hwnd : HWND, lprect : LPRECT) -> BOOL);
windows_link::link!("user32.dll" "system" fn GetWindowThreadProcessId(hwnd : HWND, lpdwprocessid : LPDWORD) -> DWORD);
windows_link::link!("user32.dll" "system" fn IsIconic(hwnd : HWND) -> BOOL);
windows_link::link!("user32.dll" "system" fn IsWindowVisible(hwnd : HWND) -> BOOL);
windows_link::link!("user32.dll" "system" fn IsZoomed(hwnd : HWND) -> BOOL);
windows_link::link!("kernel32.dll" "system" fn K32GetProcessMemoryInfo(process : HANDLE, ppsmemcounters : PPROCESS_MEMORY_COUNTERS, cb : DWORD) -> BOOL);
windows_link::link!("user32.dll" "system" fn KillTimer(hwnd : HWND, uidevent : UINT_PTR) -> BOOL);
windows_link::link!("user32.dll" "system" fn LoadIconW(hinstance : HINSTANCE, lpiconname : PCWSTR) -> HICON);
windows_link::link!("kernel32.dll" "system" fn LocalFree(hmem : HLOCAL) -> HLOCAL);
windows_link::link!("user32.dll" "system" fn MonitorFromWindow(hwnd : HWND, dwflags : DWORD) -> HMONITOR);
windows_link::link!("ole32.dll" "system" fn OleInitialize(pvreserved : LPVOID) -> HRESULT);
windows_link::link!("ole32.dll" "system" fn OleUninitialize());
windows_link::link!("kernel32.dll" "system" fn OpenProcess(dwdesiredaccess : DWORD, binherithandle : BOOL, dwprocessid : DWORD) -> HANDLE);
windows_link::link!("advapi32.dll" "system" fn OpenProcessToken(processhandle : HANDLE, desiredaccess : DWORD, tokenhandle : PHANDLE) -> BOOL);
windows_link::link!("user32.dll" "system" fn PeekMessageW(lpmsg : LPMSG, hwnd : HWND, wmsgfiltermin : UINT, wmsgfiltermax : UINT, wremovemsg : UINT) -> BOOL);
windows_link::link!("user32.dll" "system" fn PostMessageW(hwnd : HWND, msg : UINT, wparam : WPARAM, lparam : LPARAM) -> BOOL);
windows_link::link!("user32.dll" "system" fn PostQuitMessage(nexitcode : i32));
windows_link::link!("user32.dll" "system" fn QueryDisplayConfig(flags : UINT32, numpatharrayelements : *mut UINT32, patharray : *mut DISPLAYCONFIG_PATH_INFO, nummodeinfoarrayelements : *mut UINT32, modeinfoarray : *mut DISPLAYCONFIG_MODE_INFO, currenttopologyid : *mut DISPLAYCONFIG_TOPOLOGY_ID) -> LONG);
windows_link::link!("kernel32.dll" "system" fn QueryFullProcessImageNameW(hprocess : HANDLE, dwflags : DWORD, lpexename : PWSTR, lpdwsize : PDWORD) -> BOOL);
windows_link::link!("kernel32.dll" "system" fn ReadFile(hfile : HANDLE, lpbuffer : LPVOID, nnumberofbytestoread : DWORD, lpnumberofbytesread : LPDWORD, lpoverlapped : LPOVERLAPPED) -> BOOL);
windows_link::link!("user32.dll" "system" fn RegisterClassExW(param0 : *const WNDCLASSEXW) -> ATOM);
windows_link::link!("user32.dll" "system" fn RegisterHotKey(hwnd : HWND, id : i32, fsmodifiers : UINT, vk : UINT) -> BOOL);
windows_link::link!("user32.dll" "system" fn RegisterPowerSettingNotification(hrecipient : HANDLE, powersettingguid : LPCGUID, flags : DWORD) -> HPOWERNOTIFY);
windows_link::link!("user32.dll" "system" fn RegisterWindowMessageW(lpstring : PCWSTR) -> UINT);
windows_link::link!("kernel32.dll" "system" fn ReleaseMutex(hmutex : HANDLE) -> BOOL);
windows_link::link!("kernel32.dll" "system" fn ResetEvent(hevent : HANDLE) -> BOOL);
windows_link::link!("shell32.dll" "system" fn SHQueryUserNotificationState(pquns : *mut QUERY_USER_NOTIFICATION_STATE) -> HRESULT);
windows_link::link!("kernel32.dll" "system" fn SetEvent(hevent : HANDLE) -> BOOL);
windows_link::link!("user32.dll" "system" fn SetForegroundWindow(hwnd : HWND) -> BOOL);
windows_link::link!("user32.dll" "system" fn SetProcessDpiAwarenessContext(value : DPI_AWARENESS_CONTEXT) -> BOOL);
windows_link::link!("user32.dll" "system" fn SetTimer(hwnd : HWND, nidevent : UINT_PTR, uelapse : UINT, lptimerfunc : TIMERPROC) -> UINT_PTR);
windows_link::link!("user32.dll" "system" fn SetWinEventHook(eventmin : DWORD, eventmax : DWORD, hmodwineventproc : HMODULE, pfnwineventproc : WINEVENTPROC, idprocess : DWORD, idthread : DWORD, dwflags : DWORD) -> HWINEVENTHOOK);
#[cfg(target_arch = "x86")]
windows_link::link!("user32.dll" "system" "SetWindowLongW" fn SetWindowLongPtrW(hwnd : HWND, nindex : i32, dwnewlong : LONG) -> LONG);
#[cfg(any(
    target_arch = "aarch64",
    target_arch = "arm64ec",
    target_arch = "x86_64"
))]
windows_link::link!("user32.dll" "system" fn SetWindowLongPtrW(hwnd : HWND, nindex : i32, dwnewlong : LONG_PTR) -> LONG_PTR);
windows_link::link!("shell32.dll" "system" fn ShellExecuteW(hwnd : HWND, lpoperation : PCWSTR, lpfile : PCWSTR, lpparameters : PCWSTR, lpdirectory : PCWSTR, nshowcmd : INT) -> HINSTANCE);
windows_link::link!("shell32.dll" "system" fn Shell_NotifyIconW(dwmessage : DWORD, lpdata : PNOTIFYICONDATAW) -> BOOL);
windows_link::link!("user32.dll" "system" fn SystemParametersInfoW(uiaction : UINT, uiparam : UINT, pvparam : PVOID, fwinini : UINT) -> BOOL);
windows_link::link!("user32.dll" "system" fn TrackPopupMenuEx(hmenu : HMENU, uflags : UINT, x : i32, y : i32, hwnd : HWND, lptpm : LPTPMPARAMS) -> BOOL);
windows_link::link!("user32.dll" "system" fn TranslateMessage(lpmsg : *const MSG) -> BOOL);
windows_link::link!("user32.dll" "system" fn UnhookWinEvent(hwineventhook : HWINEVENTHOOK) -> BOOL);
windows_link::link!("user32.dll" "system" fn UnregisterClassW(lpclassname : PCWSTR, hinstance : HINSTANCE) -> BOOL);
windows_link::link!("user32.dll" "system" fn UnregisterHotKey(hwnd : HWND, id : i32) -> BOOL);
windows_link::link!("user32.dll" "system" fn UnregisterPowerSettingNotification(handle : HPOWERNOTIFY) -> BOOL);
windows_link::link!("kernel32.dll" "system" fn WaitForMultipleObjects(ncount : DWORD, lphandles : *const HANDLE, bwaitall : BOOL, dwmilliseconds : DWORD) -> DWORD);
windows_link::link!("kernel32.dll" "system" fn WaitForSingleObject(hhandle : HANDLE, dwmilliseconds : DWORD) -> DWORD);
windows_link::link!("kernel32.dll" "system" fn WaitNamedPipeW(lpnamedpipename : PCWSTR, ntimeout : DWORD) -> BOOL);
windows_link::link!("kernel32.dll" "system" fn WriteFile(hfile : HANDLE, lpbuffer : LPCVOID, nnumberofbytestowrite : DWORD, lpnumberofbyteswritten : LPDWORD, lpoverlapped : LPOVERLAPPED) -> BOOL);
pub const APPMODEL_ERROR_NO_PACKAGE: i32 = 15700;
pub type ATOM = u16;
pub type BOOL = i32;
pub type BYTE = u8;
pub const CHILDID_SELF: i32 = 0;
pub const COLOR_HIGHLIGHT: i32 = 13;
pub const COLOR_HIGHLIGHTTEXT: i32 = 14;
pub const COLOR_WINDOW: i32 = 5;
pub const COLOR_WINDOWFRAME: i32 = 6;
pub const COLOR_WINDOWTEXT: i32 = 8;
pub const DEVICE_NOTIFY_WINDOW_HANDLE: i32 = 0;
#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct DISPLAYCONFIG_2DREGION {
    pub cx: UINT32,
    pub cy: UINT32,
}
#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct DISPLAYCONFIG_DESKTOP_IMAGE_INFO {
    pub PathSourceSize: POINTL,
    pub DesktopImageRegion: RECTL,
    pub DesktopImageClip: RECTL,
}
pub const DISPLAYCONFIG_DEVICE_INFO_GET_SOURCE_NAME: DISPLAYCONFIG_DEVICE_INFO_TYPE = 1;
pub const DISPLAYCONFIG_DEVICE_INFO_GET_TARGET_NAME: DISPLAYCONFIG_DEVICE_INFO_TYPE = 2;
#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct DISPLAYCONFIG_DEVICE_INFO_HEADER {
    pub r#type: DISPLAYCONFIG_DEVICE_INFO_TYPE,
    pub size: UINT32,
    pub adapterId: LUID,
    pub id: UINT32,
}
pub type DISPLAYCONFIG_DEVICE_INFO_TYPE = i32;
#[repr(C)]
#[derive(Clone, Copy)]
pub struct DISPLAYCONFIG_MODE_INFO {
    pub infoType: DISPLAYCONFIG_MODE_INFO_TYPE,
    pub id: UINT32,
    pub adapterId: LUID,
    pub Anonymous: DISPLAYCONFIG_MODE_INFO_0,
}
impl Default for DISPLAYCONFIG_MODE_INFO {
    fn default() -> Self {
        unsafe { core::mem::zeroed() }
    }
}
#[repr(C)]
#[derive(Clone, Copy)]
pub union DISPLAYCONFIG_MODE_INFO_0 {
    pub targetMode: DISPLAYCONFIG_TARGET_MODE,
    pub sourceMode: DISPLAYCONFIG_SOURCE_MODE,
    pub desktopImageInfo: DISPLAYCONFIG_DESKTOP_IMAGE_INFO,
}
impl Default for DISPLAYCONFIG_MODE_INFO_0 {
    fn default() -> Self {
        unsafe { core::mem::zeroed() }
    }
}
pub type DISPLAYCONFIG_MODE_INFO_TYPE = i32;
#[repr(C)]
#[derive(Clone, Copy)]
pub struct DISPLAYCONFIG_PATH_INFO {
    pub sourceInfo: DISPLAYCONFIG_PATH_SOURCE_INFO,
    pub targetInfo: DISPLAYCONFIG_PATH_TARGET_INFO,
    pub flags: UINT32,
}
impl Default for DISPLAYCONFIG_PATH_INFO {
    fn default() -> Self {
        unsafe { core::mem::zeroed() }
    }
}
#[repr(C)]
#[derive(Clone, Copy)]
pub struct DISPLAYCONFIG_PATH_SOURCE_INFO {
    pub adapterId: LUID,
    pub id: UINT32,
    pub Anonymous: DISPLAYCONFIG_PATH_SOURCE_INFO_0,
    pub statusFlags: UINT32,
}
impl Default for DISPLAYCONFIG_PATH_SOURCE_INFO {
    fn default() -> Self {
        unsafe { core::mem::zeroed() }
    }
}
#[repr(C)]
#[derive(Clone, Copy)]
pub union DISPLAYCONFIG_PATH_SOURCE_INFO_0 {
    pub modeInfoIdx: UINT32,
    pub Anonymous: DISPLAYCONFIG_PATH_SOURCE_INFO_0_0,
}
impl Default for DISPLAYCONFIG_PATH_SOURCE_INFO_0 {
    fn default() -> Self {
        unsafe { core::mem::zeroed() }
    }
}
#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct DISPLAYCONFIG_PATH_SOURCE_INFO_0_0 {
    pub _bitfield: u32,
}
#[repr(C)]
#[derive(Clone, Copy)]
pub struct DISPLAYCONFIG_PATH_TARGET_INFO {
    pub adapterId: LUID,
    pub id: UINT32,
    pub Anonymous: DISPLAYCONFIG_PATH_TARGET_INFO_0,
    pub outputTechnology: DISPLAYCONFIG_VIDEO_OUTPUT_TECHNOLOGY,
    pub rotation: DISPLAYCONFIG_ROTATION,
    pub scaling: DISPLAYCONFIG_SCALING,
    pub refreshRate: DISPLAYCONFIG_RATIONAL,
    pub scanLineOrdering: DISPLAYCONFIG_SCANLINE_ORDERING,
    pub targetAvailable: BOOL,
    pub statusFlags: UINT32,
}
impl Default for DISPLAYCONFIG_PATH_TARGET_INFO {
    fn default() -> Self {
        unsafe { core::mem::zeroed() }
    }
}
#[repr(C)]
#[derive(Clone, Copy)]
pub union DISPLAYCONFIG_PATH_TARGET_INFO_0 {
    pub modeInfoIdx: UINT32,
    pub Anonymous: DISPLAYCONFIG_PATH_TARGET_INFO_0_0,
}
impl Default for DISPLAYCONFIG_PATH_TARGET_INFO_0 {
    fn default() -> Self {
        unsafe { core::mem::zeroed() }
    }
}
#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct DISPLAYCONFIG_PATH_TARGET_INFO_0_0 {
    pub _bitfield: u32,
}
pub type DISPLAYCONFIG_PIXELFORMAT = i32;
#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct DISPLAYCONFIG_RATIONAL {
    pub Numerator: UINT32,
    pub Denominator: UINT32,
}
pub type DISPLAYCONFIG_ROTATION = i32;
pub type DISPLAYCONFIG_SCALING = i32;
pub type DISPLAYCONFIG_SCANLINE_ORDERING = i32;
#[repr(C)]
#[derive(Clone, Copy)]
pub struct DISPLAYCONFIG_SOURCE_DEVICE_NAME {
    pub header: DISPLAYCONFIG_DEVICE_INFO_HEADER,
    pub viewGdiDeviceName: [WCHAR; 32],
}
impl Default for DISPLAYCONFIG_SOURCE_DEVICE_NAME {
    fn default() -> Self {
        unsafe { core::mem::zeroed() }
    }
}
#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct DISPLAYCONFIG_SOURCE_MODE {
    pub width: UINT32,
    pub height: UINT32,
    pub pixelFormat: DISPLAYCONFIG_PIXELFORMAT,
    pub position: POINTL,
}
#[repr(C)]
#[derive(Clone, Copy)]
pub struct DISPLAYCONFIG_TARGET_DEVICE_NAME {
    pub header: DISPLAYCONFIG_DEVICE_INFO_HEADER,
    pub flags: DISPLAYCONFIG_TARGET_DEVICE_NAME_FLAGS,
    pub outputTechnology: DISPLAYCONFIG_VIDEO_OUTPUT_TECHNOLOGY,
    pub edidManufactureId: UINT16,
    pub edidProductCodeId: UINT16,
    pub connectorInstance: UINT32,
    pub monitorFriendlyDeviceName: [WCHAR; 64],
    pub monitorDevicePath: [WCHAR; 128],
}
impl Default for DISPLAYCONFIG_TARGET_DEVICE_NAME {
    fn default() -> Self {
        unsafe { core::mem::zeroed() }
    }
}
#[repr(C)]
#[derive(Clone, Copy)]
pub struct DISPLAYCONFIG_TARGET_DEVICE_NAME_FLAGS {
    pub Anonymous: DISPLAYCONFIG_TARGET_DEVICE_NAME_FLAGS_0,
}
impl Default for DISPLAYCONFIG_TARGET_DEVICE_NAME_FLAGS {
    fn default() -> Self {
        unsafe { core::mem::zeroed() }
    }
}
#[repr(C)]
#[derive(Clone, Copy)]
pub union DISPLAYCONFIG_TARGET_DEVICE_NAME_FLAGS_0 {
    pub Anonymous: DISPLAYCONFIG_TARGET_DEVICE_NAME_FLAGS_0_0,
    pub value: UINT32,
}
impl Default for DISPLAYCONFIG_TARGET_DEVICE_NAME_FLAGS_0 {
    fn default() -> Self {
        unsafe { core::mem::zeroed() }
    }
}
#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct DISPLAYCONFIG_TARGET_DEVICE_NAME_FLAGS_0_0 {
    pub _bitfield: u32,
}
#[repr(C)]
#[derive(Clone, Copy)]
pub struct DISPLAYCONFIG_TARGET_MODE {
    pub targetVideoSignalInfo: DISPLAYCONFIG_VIDEO_SIGNAL_INFO,
}
impl Default for DISPLAYCONFIG_TARGET_MODE {
    fn default() -> Self {
        unsafe { core::mem::zeroed() }
    }
}
pub type DISPLAYCONFIG_TOPOLOGY_ID = i32;
pub type DISPLAYCONFIG_VIDEO_OUTPUT_TECHNOLOGY = i32;
#[repr(C)]
#[derive(Clone, Copy)]
pub struct DISPLAYCONFIG_VIDEO_SIGNAL_INFO {
    pub pixelRate: UINT64,
    pub hSyncFreq: DISPLAYCONFIG_RATIONAL,
    pub vSyncFreq: DISPLAYCONFIG_RATIONAL,
    pub activeSize: DISPLAYCONFIG_2DREGION,
    pub totalSize: DISPLAYCONFIG_2DREGION,
    pub Anonymous: DISPLAYCONFIG_VIDEO_SIGNAL_INFO_0,
    pub scanLineOrdering: DISPLAYCONFIG_SCANLINE_ORDERING,
}
impl Default for DISPLAYCONFIG_VIDEO_SIGNAL_INFO {
    fn default() -> Self {
        unsafe { core::mem::zeroed() }
    }
}
#[repr(C)]
#[derive(Clone, Copy)]
pub union DISPLAYCONFIG_VIDEO_SIGNAL_INFO_0 {
    pub AdditionalSignalInfo: DISPLAYCONFIG_VIDEO_SIGNAL_INFO_0_0,
    pub videoStandard: UINT32,
}
impl Default for DISPLAYCONFIG_VIDEO_SIGNAL_INFO_0 {
    fn default() -> Self {
        unsafe { core::mem::zeroed() }
    }
}
#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct DISPLAYCONFIG_VIDEO_SIGNAL_INFO_0_0 {
    pub _bitfield: u32,
}
pub type DPI_AWARENESS = i32;
pub type DPI_AWARENESS_CONTEXT = *mut DPI_AWARENESS_CONTEXT__;
pub const DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2: DPI_AWARENESS_CONTEXT = -4 as _;
#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct DPI_AWARENESS_CONTEXT__ {
    pub unused: i32,
}
pub const DPI_AWARENESS_PER_MONITOR_AWARE: DPI_AWARENESS = 2;
pub const DWMWA_CLOAKED: DWMWINDOWATTRIBUTE = 14;
pub const DWMWA_EXTENDED_FRAME_BOUNDS: DWMWINDOWATTRIBUTE = 9;
pub type DWMWINDOWATTRIBUTE = i32;
pub const DWM_CLOAKED_APP: i32 = 1;
pub const DWM_CLOAKED_INHERITED: i32 = 4;
pub const DWM_CLOAKED_SHELL: i32 = 2;
pub type DWORD = u32;
pub const ERROR_ACCESS_DENIED: i32 = 5;
pub const ERROR_ALREADY_EXISTS: i32 = 183;
pub const ERROR_BROKEN_PIPE: i32 = 109;
pub const ERROR_FILE_NOT_FOUND: i32 = 2;
pub const ERROR_HOTKEY_ALREADY_REGISTERED: i32 = 1409;
pub const ERROR_INSUFFICIENT_BUFFER: i32 = 122;
pub const ERROR_IO_PENDING: i32 = 997;
pub const ERROR_MORE_DATA: i32 = 234;
pub const ERROR_NO_DATA: i32 = 232;
pub const ERROR_OPERATION_ABORTED: i32 = 995;
pub const ERROR_PIPE_BUSY: i32 = 231;
pub const ERROR_PIPE_CONNECTED: i32 = 535;
pub const ERROR_PIPE_NOT_CONNECTED: i32 = 233;
pub const ERROR_SUCCESS: i32 = 0;
pub const EVENT_OBJECT_CREATE: i32 = 32768;
pub const EVENT_OBJECT_DESTROY: i32 = 32769;
pub const EVENT_OBJECT_HIDE: i32 = 32771;
pub const EVENT_OBJECT_LOCATIONCHANGE: i32 = 32779;
pub const EVENT_OBJECT_SHOW: i32 = 32770;
pub const EVENT_SYSTEM_FOREGROUND: i32 = 3;
pub const EVENT_SYSTEM_MINIMIZEEND: i32 = 23;
pub const EVENT_SYSTEM_MINIMIZESTART: i32 = 22;
pub const EVENT_SYSTEM_MOVESIZEEND: i32 = 11;
pub const FILE_FLAG_FIRST_PIPE_INSTANCE: i32 = 524288;
pub const FILE_FLAG_OVERLAPPED: i32 = 1073741824;
pub const GENERIC_READ: u32 = 2147483648;
pub const GENERIC_WRITE: i32 = 1073741824;
#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct GUID {
    pub data1: u32,
    pub data2: u16,
    pub data3: u16,
    pub data4: [u8; 8],
}
pub const GUID_POWER_SAVING_STATUS: GUID = GUID {
    data1: 0xe00958c0,
    data2: 0xc213,
    data3: 0x4ace,
    data4: [172, 119, 254, 204, 237, 46, 238, 165],
};
pub const GWLP_USERDATA: i32 = -21;
pub const GWL_EXSTYLE: i32 = -20;
pub type HANDLE = *mut core::ffi::c_void;
pub type HBRUSH = *mut HBRUSH__;
#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct HBRUSH__ {
    pub unused: i32,
}
pub const HCF_HIGHCONTRASTON: i32 = 1;
pub type HCURSOR = *mut HICON__;
pub type HDC = *mut HDC__;
#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct HDC__ {
    pub unused: i32,
}
pub type HICON = *mut HICON__;
#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct HICON__ {
    pub unused: i32,
}
#[repr(C)]
#[derive(Clone, Copy)]
pub struct HIGHCONTRASTW {
    pub cbSize: UINT,
    pub dwFlags: DWORD,
    pub lpszDefaultScheme: PWSTR,
}
impl Default for HIGHCONTRASTW {
    fn default() -> Self {
        unsafe { core::mem::zeroed() }
    }
}
pub type HINSTANCE = *mut HINSTANCE__;
#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct HINSTANCE__ {
    pub unused: i32,
}
pub type HLOCAL = *mut core::ffi::c_void;
pub type HMENU = *mut HMENU__;
#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct HMENU__ {
    pub unused: i32,
}
pub type HMODULE = *mut HINSTANCE__;
pub type HMONITOR = *mut HMONITOR__;
#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct HMONITOR__ {
    pub unused: i32,
}
pub type HPOWERNOTIFY = *mut core::ffi::c_void;
pub type HRESULT = i32;
pub type HWINEVENTHOOK = *mut HWINEVENTHOOK__;
#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct HWINEVENTHOOK__ {
    pub unused: i32,
}
pub type HWND = *mut HWND__;
#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct HWND__ {
    pub unused: i32,
}
pub const IDI_APPLICATION: PCSTR = 32512 as _;
pub const INFINITE: u32 = 4294967295;
pub type INT = i32;
pub const INVALID_HANDLE_VALUE: HANDLE = -1 as _;
pub type LONG = i32;
pub type LONG_PTR = isize;
pub type LPARAM = isize;
pub type LPCGUID = *const GUID;
pub type LPCRECT = *const RECT;
pub type LPCVOID = *const core::ffi::c_void;
pub type LPDWORD = *mut u32;
pub type LPMONITORINFO = *mut MONITORINFO;
pub type LPMSG = *mut MSG;
pub type LPOVERLAPPED = *mut OVERLAPPED;
pub type LPPOINT = *mut POINT;
pub type LPRECT = *mut RECT;
pub type LPSECURITY_ATTRIBUTES = *mut SECURITY_ATTRIBUTES;
pub type LPSYSTEM_POWER_STATUS = *mut SYSTEM_POWER_STATUS;
pub type LPTPMPARAMS = *mut TPMPARAMS;
pub type LPVOID = *mut core::ffi::c_void;
pub type LRESULT = isize;
#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct LUID {
    pub LowPart: DWORD,
    pub HighPart: LONG,
}
pub const MDT_EFFECTIVE_DPI: MONITOR_DPI_TYPE = 0;
pub const MF_CHECKED: i32 = 8;
pub const MF_ENABLED: i32 = 0;
pub const MF_GRAYED: i32 = 1;
pub const MF_POPUP: i32 = 16;
pub const MF_SEPARATOR: i32 = 2048;
pub const MF_STRING: i32 = 0;
pub const MF_UNCHECKED: i32 = 0;
pub const MOD_ALT: i32 = 1;
pub const MOD_CONTROL: i32 = 2;
pub const MOD_NOREPEAT: i32 = 16384;
pub const MOD_SHIFT: i32 = 4;
pub const MOD_WIN: i32 = 8;
pub type MONITORENUMPROC = Option<
    unsafe extern "system" fn(
        param0: HMONITOR,
        param1: HDC,
        param2: LPRECT,
        param3: LPARAM,
    ) -> BOOL,
>;
#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct MONITORINFO {
    pub cbSize: DWORD,
    pub rcMonitor: RECT,
    pub rcWork: RECT,
    pub dwFlags: DWORD,
}
#[repr(C)]
#[derive(Clone, Copy)]
pub struct MONITORINFOEXW {
    pub base: MONITORINFO,
    pub szDevice: [WCHAR; 32],
}
impl Default for MONITORINFOEXW {
    fn default() -> Self {
        unsafe { core::mem::zeroed() }
    }
}
pub const MONITORINFOF_PRIMARY: i32 = 1;
pub const MONITOR_DEFAULTTONEAREST: i32 = 2;
pub type MONITOR_DPI_TYPE = i32;
#[repr(C)]
#[derive(Clone, Copy)]
pub struct MSG {
    pub hwnd: HWND,
    pub message: UINT,
    pub wParam: WPARAM,
    pub lParam: LPARAM,
    pub time: DWORD,
    pub pt: POINT,
}
impl Default for MSG {
    fn default() -> Self {
        unsafe { core::mem::zeroed() }
    }
}
pub const NIF_GUID: i32 = 32;
pub const NIF_ICON: i32 = 2;
pub const NIF_INFO: i32 = 16;
pub const NIF_MESSAGE: i32 = 1;
pub const NIF_SHOWTIP: i32 = 128;
pub const NIF_TIP: i32 = 4;
pub const NIM_ADD: i32 = 0;
pub const NIM_DELETE: i32 = 2;
pub const NIM_MODIFY: i32 = 1;
pub const NIM_SETFOCUS: i32 = 3;
pub const NIM_SETVERSION: i32 = 4;
pub const NIN_KEYSELECT: i32 = 1025;
pub const NIN_SELECT: i32 = 1024;
#[repr(C, packed(1))]
#[cfg(target_arch = "x86")]
#[derive(Clone, Copy)]
pub struct NOTIFYICONDATAW {
    pub cbSize: DWORD,
    pub hWnd: HWND,
    pub uID: UINT,
    pub uFlags: UINT,
    pub uCallbackMessage: UINT,
    pub hIcon: HICON,
    pub szTip: [WCHAR; 128],
    pub dwState: DWORD,
    pub dwStateMask: DWORD,
    pub szInfo: [WCHAR; 256],
    pub Anonymous: NOTIFYICONDATAW_0,
    pub szInfoTitle: [WCHAR; 64],
    pub dwInfoFlags: DWORD,
    pub guidItem: GUID,
    pub hBalloonIcon: HICON,
}
#[cfg(target_arch = "x86")]
impl Default for NOTIFYICONDATAW {
    fn default() -> Self {
        unsafe { core::mem::zeroed() }
    }
}
#[repr(C, packed(1))]
#[cfg(target_arch = "x86")]
#[derive(Clone, Copy)]
pub union NOTIFYICONDATAW_0 {
    pub uTimeout: UINT,
    pub uVersion: UINT,
}
#[cfg(target_arch = "x86")]
impl Default for NOTIFYICONDATAW_0 {
    fn default() -> Self {
        unsafe { core::mem::zeroed() }
    }
}
#[repr(C)]
#[cfg(any(
    target_arch = "aarch64",
    target_arch = "arm64ec",
    target_arch = "x86_64"
))]
#[derive(Clone, Copy)]
pub struct NOTIFYICONDATAW {
    pub cbSize: DWORD,
    pub hWnd: HWND,
    pub uID: UINT,
    pub uFlags: UINT,
    pub uCallbackMessage: UINT,
    pub hIcon: HICON,
    pub szTip: [WCHAR; 128],
    pub dwState: DWORD,
    pub dwStateMask: DWORD,
    pub szInfo: [WCHAR; 256],
    pub Anonymous: NOTIFYICONDATAW_0,
    pub szInfoTitle: [WCHAR; 64],
    pub dwInfoFlags: DWORD,
    pub guidItem: GUID,
    pub hBalloonIcon: HICON,
}
#[cfg(any(
    target_arch = "aarch64",
    target_arch = "arm64ec",
    target_arch = "x86_64"
))]
impl Default for NOTIFYICONDATAW {
    fn default() -> Self {
        unsafe { core::mem::zeroed() }
    }
}
#[repr(C)]
#[cfg(any(
    target_arch = "aarch64",
    target_arch = "arm64ec",
    target_arch = "x86_64"
))]
#[derive(Clone, Copy)]
pub union NOTIFYICONDATAW_0 {
    pub uTimeout: UINT,
    pub uVersion: UINT,
}
#[cfg(any(
    target_arch = "aarch64",
    target_arch = "arm64ec",
    target_arch = "x86_64"
))]
impl Default for NOTIFYICONDATAW_0 {
    fn default() -> Self {
        unsafe { core::mem::zeroed() }
    }
}
pub const NOTIFYICON_VERSION_4: i32 = 4;
pub type NTSTATUS = i32;
pub const OBJID_WINDOW: LONG = 0x0_u32 as _;
pub const OPEN_EXISTING: i32 = 3;
#[repr(C)]
#[derive(Clone, Copy)]
pub struct OVERLAPPED {
    pub Internal: ULONG_PTR,
    pub InternalHigh: ULONG_PTR,
    pub Anonymous: OVERLAPPED_0,
    pub hEvent: HANDLE,
}
impl Default for OVERLAPPED {
    fn default() -> Self {
        unsafe { core::mem::zeroed() }
    }
}
#[repr(C)]
#[derive(Clone, Copy)]
pub union OVERLAPPED_0 {
    pub Anonymous: OVERLAPPED_0_0,
    pub Pointer: PVOID,
}
impl Default for OVERLAPPED_0 {
    fn default() -> Self {
        unsafe { core::mem::zeroed() }
    }
}
#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct OVERLAPPED_0_0 {
    pub Offset: DWORD,
    pub OffsetHigh: DWORD,
}
pub const PBT_POWERSETTINGCHANGE: i32 = 32787;
pub type PCSTR = *const u8;
pub type PCWSTR = *const u16;
pub type PDWORD = *mut u32;
pub type PHANDLE = *mut *mut core::ffi::c_void;
pub const PIPE_ACCESS_DUPLEX: i32 = 3;
pub const PIPE_READMODE_BYTE: i32 = 0;
pub const PIPE_REJECT_REMOTE_CLIENTS: i32 = 8;
pub const PIPE_TYPE_BYTE: i32 = 0;
pub const PIPE_UNLIMITED_INSTANCES: i32 = 255;
pub const PIPE_WAIT: i32 = 0;
pub const PM_REMOVE: i32 = 1;
pub type PNOTIFYICONDATAW = *mut NOTIFYICONDATAW;
#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct POINT {
    pub x: LONG,
    pub y: LONG,
}
#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct POINTL {
    pub x: LONG,
    pub y: LONG,
}
#[repr(C)]
#[derive(Clone, Copy)]
pub struct POWERBROADCAST_SETTING {
    pub PowerSetting: GUID,
    pub DataLength: DWORD,
    pub Data: [UCHAR; 1],
}
impl Default for POWERBROADCAST_SETTING {
    fn default() -> Self {
        unsafe { core::mem::zeroed() }
    }
}
pub type PPROCESS_MEMORY_COUNTERS = *mut PROCESS_MEMORY_COUNTERS;
#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct PROCESS_MEMORY_COUNTERS {
    pub cb: DWORD,
    pub PageFaultCount: DWORD,
    pub PeakWorkingSetSize: SIZE_T,
    pub WorkingSetSize: SIZE_T,
    pub QuotaPeakPagedPoolUsage: SIZE_T,
    pub QuotaPagedPoolUsage: SIZE_T,
    pub QuotaPeakNonPagedPoolUsage: SIZE_T,
    pub QuotaNonPagedPoolUsage: SIZE_T,
    pub PagefileUsage: SIZE_T,
    pub PeakPagefileUsage: SIZE_T,
}
#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct PROCESS_MEMORY_COUNTERS_EX {
    pub cb: DWORD,
    pub PageFaultCount: DWORD,
    pub PeakWorkingSetSize: SIZE_T,
    pub WorkingSetSize: SIZE_T,
    pub QuotaPeakPagedPoolUsage: SIZE_T,
    pub QuotaPagedPoolUsage: SIZE_T,
    pub QuotaPeakNonPagedPoolUsage: SIZE_T,
    pub QuotaNonPagedPoolUsage: SIZE_T,
    pub PagefileUsage: SIZE_T,
    pub PeakPagefileUsage: SIZE_T,
    pub PrivateUsage: SIZE_T,
}
pub const PROCESS_QUERY_LIMITED_INFORMATION: i32 = 4096;
pub type PSECURITY_DESCRIPTOR = *mut core::ffi::c_void;
pub type PSID = *mut core::ffi::c_void;
pub type PULONG = *mut u32;
pub type PVOID = *mut core::ffi::c_void;
pub type PWSTR = *mut u16;
pub const QDC_ONLY_ACTIVE_PATHS: i32 = 2;
pub type QUERY_USER_NOTIFICATION_STATE = i32;
pub const QUNS_ACCEPTS_NOTIFICATIONS: QUERY_USER_NOTIFICATION_STATE = 5;
pub const QUNS_APP: QUERY_USER_NOTIFICATION_STATE = 7;
pub const QUNS_BUSY: QUERY_USER_NOTIFICATION_STATE = 2;
pub const QUNS_NOT_PRESENT: QUERY_USER_NOTIFICATION_STATE = 1;
pub const QUNS_PRESENTATION_MODE: QUERY_USER_NOTIFICATION_STATE = 4;
pub const QUNS_QUIET_TIME: QUERY_USER_NOTIFICATION_STATE = 6;
pub const QUNS_RUNNING_D3D_FULL_SCREEN: QUERY_USER_NOTIFICATION_STATE = 3;
#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct RECT {
    pub left: LONG,
    pub top: LONG,
    pub right: LONG,
    pub bottom: LONG,
}
#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct RECTL {
    pub left: LONG,
    pub top: LONG,
    pub right: LONG,
    pub bottom: LONG,
}
pub const SDDL_REVISION_1: i32 = 1;
#[repr(C)]
#[derive(Clone, Copy)]
pub struct SECURITY_ATTRIBUTES {
    pub nLength: DWORD,
    pub lpSecurityDescriptor: LPVOID,
    pub bInheritHandle: BOOL,
}
impl Default for SECURITY_ATTRIBUTES {
    fn default() -> Self {
        unsafe { core::mem::zeroed() }
    }
}
pub const SECURITY_IDENTIFICATION: i32 = 65536;
pub const SECURITY_SQOS_PRESENT: i32 = 1048576;
#[repr(C)]
#[derive(Clone, Copy)]
pub struct SID_AND_ATTRIBUTES {
    pub Sid: PSID,
    pub Attributes: DWORD,
}
impl Default for SID_AND_ATTRIBUTES {
    fn default() -> Self {
        unsafe { core::mem::zeroed() }
    }
}
pub type SIZE_T = usize;
pub const SPI_GETCLIENTAREAANIMATION: i32 = 4162;
pub const SPI_GETHIGHCONTRAST: i32 = 66;
pub const SW_SHOWNORMAL: i32 = 1;
#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct SYSTEM_POWER_STATUS {
    pub ACLineStatus: BYTE,
    pub BatteryFlag: BYTE,
    pub BatteryLifePercent: BYTE,
    pub SystemStatusFlag: BYTE,
    pub BatteryLifeTime: DWORD,
    pub BatteryFullLifeTime: DWORD,
}
pub type TIMERPROC =
    Option<unsafe extern "system" fn(param0: HWND, param1: UINT, param2: UINT_PTR, param3: DWORD)>;
pub type TOKEN_INFORMATION_CLASS = i32;
pub const TOKEN_QUERY: i32 = 8;
#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct TOKEN_USER {
    pub User: SID_AND_ATTRIBUTES,
}
#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct TPMPARAMS {
    pub cbSize: UINT,
    pub rcExclude: RECT,
}
pub const TPM_BOTTOMALIGN: i32 = 32;
pub const TPM_LEFTALIGN: i32 = 0;
pub const TPM_NONOTIFY: i32 = 128;
pub const TPM_RETURNCMD: i32 = 256;
pub const TPM_RIGHTBUTTON: i32 = 2;
pub const TokenUser: TOKEN_INFORMATION_CLASS = 1;
pub type UCHAR = u8;
pub type UINT = u32;
pub type UINT16 = u16;
pub type UINT32 = u32;
pub type UINT64 = u64;
pub type UINT_PTR = usize;
pub type ULONG_PTR = usize;
pub const WAIT_FAILED: DWORD = 4294967295;
pub const WAIT_OBJECT_0: NTSTATUS = 0x0_u32 as _;
pub const WAIT_TIMEOUT: i32 = 258;
pub type WCHAR = u16;
pub type WINEVENTPROC = Option<
    unsafe extern "system" fn(
        hwineventhook: HWINEVENTHOOK,
        event: DWORD,
        hwnd: HWND,
        idobject: LONG,
        idchild: LONG,
        ideventthread: DWORD,
        dwmseventtime: DWORD,
    ),
>;
pub const WINEVENT_OUTOFCONTEXT: i32 = 0;
pub const WINEVENT_SKIPOWNPROCESS: i32 = 2;
pub const WM_APP: i32 = 32768;
pub const WM_CLOSE: i32 = 16;
pub const WM_CONTEXTMENU: i32 = 123;
pub const WM_DESTROY: i32 = 2;
pub const WM_DISPLAYCHANGE: i32 = 126;
pub const WM_DWMCOLORIZATIONCOLORCHANGED: i32 = 800;
pub const WM_ENDSESSION: i32 = 22;
pub const WM_HOTKEY: i32 = 786;
pub const WM_LBUTTONUP: i32 = 514;
pub const WM_NULL: i32 = 0;
pub const WM_POWERBROADCAST: i32 = 536;
pub const WM_QUERYENDSESSION: i32 = 17;
pub const WM_QUIT: i32 = 18;
pub const WM_RBUTTONUP: i32 = 517;
pub const WM_SETTINGCHANGE: i32 = 26;
pub const WM_SYSCOLORCHANGE: i32 = 21;
pub const WM_THEMECHANGED: i32 = 794;
pub const WM_TIMER: i32 = 275;
pub const WM_USER: i32 = 1024;
#[repr(C)]
#[derive(Clone, Copy)]
pub struct WNDCLASSEXW {
    pub cbSize: UINT,
    pub style: UINT,
    pub lpfnWndProc: WNDPROC,
    pub cbClsExtra: i32,
    pub cbWndExtra: i32,
    pub hInstance: HINSTANCE,
    pub hIcon: HICON,
    pub hCursor: HCURSOR,
    pub hbrBackground: HBRUSH,
    pub lpszMenuName: PCWSTR,
    pub lpszClassName: PCWSTR,
    pub hIconSm: HICON,
}
impl Default for WNDCLASSEXW {
    fn default() -> Self {
        unsafe { core::mem::zeroed() }
    }
}
pub type WNDENUMPROC = Option<unsafe extern "system" fn(param0: HWND, param1: LPARAM) -> BOOL>;
pub type WNDPROC = Option<
    unsafe extern "system" fn(
        param0: HWND,
        param1: UINT,
        param2: WPARAM,
        param3: LPARAM,
    ) -> LRESULT,
>;
pub type WPARAM = usize;
pub const WS_EX_APPWINDOW: i32 = 262144;
pub const WS_EX_TOOLWINDOW: i32 = 128;
pub const WS_POPUP: u32 = 2147483648;
