//! `windows-bindgen 0.101` committed-bindings generator and verification test.
//!
//! Run `cargo test -p ijad-win32 --test bindgen_sync -- --ignored` whenever the
//! Win32/WinRT API filter list changes, then inspect and commit the updated
//! `src/bindings.rs` and `src/winrt_bindings.rs`.

use std::path::PathBuf;

const RUSTFMT_CONFIG: &str = "edition=2024,max_width=100,newline_style=Unix,use_field_init_shorthand=true,use_try_shorthand=true";

const WIN32_FILTERS: &[&str] = &[
    // Process, handle, synchronization & overlapped I/O
    "CloseHandle",
    "LocalFree",
    "GetLastError",
    "GetCurrentProcess",
    "GetProcessHandleCount",
    "CreateEventW",
    "SetEvent",
    "ResetEvent",
    "WaitForSingleObject",
    "WaitForMultipleObjects",
    "CancelIoEx",
    "GetOverlappedResult",
    "INVALID_HANDLE_VALUE",
    "WAIT_OBJECT_0",
    "WAIT_TIMEOUT",
    "WAIT_FAILED",
    "INFINITE",
    // Security, user SID & SDDL
    "OpenProcessToken",
    "GetTokenInformation",
    "ConvertSidToStringSidW",
    "ConvertStringSecurityDescriptorToSecurityDescriptorW",
    "TOKEN_QUERY",
    "TokenUser",
    "TOKEN_USER",
    "SDDL_REVISION_1",
    // Named Pipes
    "CreateNamedPipeW",
    "ConnectNamedPipe",
    "DisconnectNamedPipe",
    "FlushFileBuffers",
    "CreateFileW",
    "WaitNamedPipeW",
    "ReadFile",
    "WriteFile",
    "GetNamedPipeClientProcessId",
    "PIPE_ACCESS_DUPLEX",
    "FILE_FLAG_OVERLAPPED",
    "FILE_FLAG_FIRST_PIPE_INSTANCE",
    "PIPE_TYPE_BYTE",
    "PIPE_READMODE_BYTE",
    "PIPE_WAIT",
    "PIPE_REJECT_REMOTE_CLIENTS",
    "PIPE_UNLIMITED_INSTANCES",
    "GENERIC_READ",
    "GENERIC_WRITE",
    "OPEN_EXISTING",
    "SECURITY_SQOS_PRESENT",
    "SECURITY_IDENTIFICATION",
    // Common Win32 error codes
    "ERROR_SUCCESS",
    "ERROR_FILE_NOT_FOUND",
    "ERROR_ACCESS_DENIED",
    "ERROR_INSUFFICIENT_BUFFER",
    "ERROR_ALREADY_EXISTS",
    "ERROR_BROKEN_PIPE",
    "ERROR_PIPE_BUSY",
    "ERROR_NO_DATA",
    "ERROR_PIPE_NOT_CONNECTED",
    "ERROR_PIPE_CONNECTED",
    "ERROR_MORE_DATA",
    "ERROR_OPERATION_ABORTED",
    "ERROR_IO_PENDING",
    // PerMonitorV2 DPI & Display / EDID topology
    "SetProcessDpiAwarenessContext",
    "GetThreadDpiAwarenessContext",
    "GetAwarenessFromDpiAwarenessContext",
    "GetDpiForWindow",
    "GetDpiForSystem",
    "GetDpiForMonitor",
    "DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2",
    "DPI_AWARENESS_PER_MONITOR_AWARE",
    "MDT_EFFECTIVE_DPI",
    "GetDisplayConfigBufferSizes",
    "QueryDisplayConfig",
    "DisplayConfigGetDeviceInfo",
    "QDC_ONLY_ACTIVE_PATHS",
    "DISPLAYCONFIG_DEVICE_INFO_GET_SOURCE_NAME",
    "DISPLAYCONFIG_DEVICE_INFO_GET_TARGET_NAME",
    "DISPLAYCONFIG_SOURCE_DEVICE_NAME",
    "DISPLAYCONFIG_TARGET_DEVICE_NAME",
    "EnumDisplayMonitors",
    "GetMonitorInfoW",
    "MONITORINFOEXW",
    "MONITORINFOF_PRIMARY",
    // Single-instance Named Mutex
    "CreateMutexW",
    "ReleaseMutex",
    // System Tray, TaskbarCreated & hidden message window host
    "Shell_NotifyIconW",
    "RegisterWindowMessageW",
    "RegisterClassExW",
    "UnregisterClassW",
    "CreateWindowExW",
    "DestroyWindow",
    "DefWindowProcW",
    "GetModuleHandleW",
    "PostMessageW",
    "LoadIconW",
    "DestroyIcon",
    "WNDCLASSEXW",
    "WS_POPUP",
    "WM_USER",
    "WM_APP",
    "NOTIFYICONDATAW",
    "NOTIFYICON_VERSION_4",
    "NIM_ADD",
    "NIM_MODIFY",
    "NIM_DELETE",
    "NIM_SETVERSION",
    "NIM_SETFOCUS",
    "NIF_MESSAGE",
    "NIF_ICON",
    "NIF_TIP",
    "NIF_INFO",
    "NIF_GUID",
    "NIF_SHOWTIP",
    "NIN_SELECT",
    "NIN_KEYSELECT",
    "WM_CONTEXTMENU",
    "WM_LBUTTONUP",
    "WM_RBUTTONUP",
    "IDI_APPLICATION",
    // Global Hotkeys
    "RegisterHotKey",
    "UnregisterHotKey",
    "MOD_ALT",
    "MOD_CONTROL",
    "MOD_SHIFT",
    "MOD_WIN",
    "MOD_NOREPEAT",
    "WM_HOTKEY",
    "ERROR_HOTKEY_ALREADY_REGISTERED",
    // MSIX Package Identity
    "GetCurrentPackageFullName",
    "APPMODEL_ERROR_NO_PACKAGE",
];

const WINRT_FILTERS: &[&str] = &[
    "Windows.ApplicationModel.StartupTask::GetAsync",
    "Windows.ApplicationModel.IStartupTask",
    "Windows.ApplicationModel.StartupTaskState",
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
        .filters(WINRT_FILTERS)
        .rustfmt(RUSTFMT_CONFIG)
        .output(src_dir.join("winrt_bindings.rs"))
        .write();
}
