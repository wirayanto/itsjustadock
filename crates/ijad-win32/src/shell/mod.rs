//! Windows Shell integration primitives: System Tray (`Shell_NotifyIconW` v4 +
//! `TaskbarCreated`) and global zero-hook hotkeys (`RegisterHotKey`).

pub mod hotkeys;
pub mod tray;

pub use hotkeys::{
    HotkeyConflictInfo, WIN32_MOD_ALT, WIN32_MOD_CONTROL, WIN32_MOD_NOREPEAT, WIN32_MOD_SHIFT,
    WIN32_MOD_WIN, Win32HotkeyChord, map_key_name_to_vk, translate_hotkey_binding,
};
#[cfg(windows)]
pub use hotkeys::{HotkeyRegistration, HotkeyRegistry, RegisteredHotkey, RegistryInsertStatus};
pub use tray::{
    DEFAULT_TRAY_CALLBACK_MESSAGE, TASKBAR_CREATED_MESSAGE_NAME, TRAY_TOOLTIP_CAPACITY,
    TrayCallbackEvent, TrayCallbackKind, TrayIconConfig,
};
#[cfg(windows)]
pub use tray::{TrayIcon, register_taskbar_created_message};
