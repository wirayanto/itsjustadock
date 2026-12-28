//! Windows Shell integration primitives: System Tray (`Shell_NotifyIconW` v4 +
//! `TaskbarCreated`) and global zero-hook hotkeys (`RegisterHotKey`).

pub mod host;
pub mod hotkeys;
pub mod menu;
pub mod tray;

pub use host::{
    CoreHostEvent, CoreLoopControl, DEBUG_HUD_TIMER_ID, SMOKE_EXIT_TIMER_ID, WM_APP_APPEARANCE,
    WM_APP_QUIT, WM_APP_TRAY, WM_APP_WAKE,
};
#[cfg(windows)]
pub use host::{CoreHostWakeHandle, CoreMessageHost};
pub use hotkeys::{
    HotkeyConflictInfo, WIN32_MOD_ALT, WIN32_MOD_CONTROL, WIN32_MOD_NOREPEAT, WIN32_MOD_SHIFT,
    WIN32_MOD_WIN, Win32HotkeyChord, map_key_name_to_vk, translate_hotkey_binding,
};
#[cfg(windows)]
pub use hotkeys::{HotkeyRegistration, HotkeyRegistry, RegisteredHotkey, RegistryInsertStatus};
pub use menu::TrayMenuItem;
#[cfg(windows)]
pub use menu::{OwnedMenu, open_directory_in_explorer, show_popup_menu};
pub use tray::{
    DEFAULT_TRAY_CALLBACK_MESSAGE, TASKBAR_CREATED_MESSAGE_NAME, TRAY_TOOLTIP_CAPACITY,
    TrayCallbackEvent, TrayCallbackKind, TrayIconConfig,
};
#[cfg(windows)]
pub use tray::{TrayIcon, register_taskbar_created_message};
