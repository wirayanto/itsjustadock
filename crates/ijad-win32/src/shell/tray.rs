//! Windows 11 System Tray (`Shell_NotifyIconW` v4 + `TaskbarCreated` Explorer
//! restart recovery, `RESEARCH.md` Topic 40 & `BUILD_PLAN.md` P0-06).

use ijad_core::WindowId;

/// Broadcast window message registered via `RegisterWindowMessageW("TaskbarCreated")`
/// to restore the tray icon automatically whenever `explorer.exe` restarts.
pub const TASKBAR_CREATED_MESSAGE_NAME: &str = "TaskbarCreated";

/// Maximum UTF-16 code units (including NUL terminator) in `NOTIFYICONDATAW::szTip`.
pub const TRAY_TOOLTIP_CAPACITY: usize = 128;

/// Default custom callback message (`WM_APP + 1`) used for tray icon events.
pub const DEFAULT_TRAY_CALLBACK_MESSAGE: u32 = 0x8001;

/// High-level event decoded from a `NOTIFYICON_VERSION_4` tray callback message.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TrayCallbackKind {
    /// Primary activation via mouse click (`NIN_SELECT` or `WM_LBUTTONUP`).
    Select,
    /// Keyboard activation via Space/Enter (`NIN_KEYSELECT`).
    KeySelect,
    /// Context menu request (`WM_CONTEXTMENU` or `WM_RBUTTONUP`).
    ContextMenu,
    /// Unhandled raw Win32 notification code.
    Other(u16),
}

/// Decoded `NOTIFYICON_VERSION_4` callback payload (`wparam`, `lparam`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TrayCallbackEvent {
    /// Decoded notification action.
    pub kind: TrayCallbackKind,
    /// Tray icon identifier (`HIWORD(lparam)`).
    pub icon_id: u16,
    /// Anchor screen X coordinate in physical pixels (`GET_X_LPARAM(wparam)`).
    pub anchor_x: i32,
    /// Anchor screen Y coordinate in physical pixels (`GET_Y_LPARAM(wparam)`).
    pub anchor_y: i32,
}

impl TrayCallbackEvent {
    /// Win32 `WM_CONTEXTMENU` (`0x007B`).
    pub const MSG_CONTEXT_MENU: u16 = 0x007B;
    /// Win32 `WM_LBUTTONUP` (`0x0202`).
    pub const MSG_LBUTTON_UP: u16 = 0x0202;
    /// Win32 `WM_RBUTTONUP` (`0x0205`).
    pub const MSG_RBUTTON_UP: u16 = 0x0205;
    /// Shell `NIN_SELECT` (`0x0400`).
    pub const MSG_NIN_SELECT: u16 = 0x0400;
    /// Shell `NIN_KEYSELECT` (`0x0401`).
    pub const MSG_NIN_KEYSELECT: u16 = 0x0401;

    /// Parses raw `NOTIFYICON_VERSION_4` `wparam` and `lparam` values into a
    /// structured [`TrayCallbackEvent`], preserving signed multi-monitor screen
    /// coordinates.
    #[must_use]
    pub const fn parse_v4(wparam: usize, lparam: isize) -> Self {
        let lp = lparam as usize;
        let raw_msg = (lp & 0xFFFF) as u16;
        let icon_id = ((lp >> 16) & 0xFFFF) as u16;
        let anchor_x = (wparam & 0xFFFF) as u16 as i16 as i32;
        let anchor_y = ((wparam >> 16) & 0xFFFF) as u16 as i16 as i32;

        let kind = match raw_msg {
            Self::MSG_NIN_SELECT | Self::MSG_LBUTTON_UP => TrayCallbackKind::Select,
            Self::MSG_NIN_KEYSELECT => TrayCallbackKind::KeySelect,
            Self::MSG_CONTEXT_MENU | Self::MSG_RBUTTON_UP => TrayCallbackKind::ContextMenu,
            other => TrayCallbackKind::Other(other),
        };

        Self {
            kind,
            icon_id,
            anchor_x,
            anchor_y,
        }
    }
}

/// Configuration for creating a Windows 11 [`TrayIcon`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TrayIconConfig {
    /// Owner hidden top-level `HWND` receiving tray notifications and `TaskbarCreated`.
    pub owner_window: WindowId,
    /// Application-defined tray icon ID.
    pub id: u32,
    /// Custom window message ID (`>= WM_APP`) posted when the user interacts with the icon.
    pub callback_message: u32,
    /// Localized hover tooltip text (automatically truncated safely to 127 UTF-16 code units).
    pub tooltip: String,
    /// Optional stable 16-byte GUID identifying this tray icon to Windows Shell.
    pub guid: Option<[u8; 16]>,
}

impl TrayIconConfig {
    /// Creates a [`TrayIconConfig`] with [`DEFAULT_TRAY_CALLBACK_MESSAGE`].
    #[must_use]
    pub fn new(owner_window: WindowId, id: u32, tooltip: impl Into<String>) -> Self {
        Self {
            owner_window,
            id,
            callback_message: DEFAULT_TRAY_CALLBACK_MESSAGE,
            tooltip: tooltip.into(),
            guid: None,
        }
    }

    /// Overrides the callback message ID posted to `owner_window`.
    #[must_use]
    pub const fn with_callback_message(mut self, callback_message: u32) -> Self {
        self.callback_message = callback_message;
        self
    }

    /// Assigns a stable 16-byte GUID (`NIF_GUID`) for this tray icon.
    #[must_use]
    pub const fn with_guid(mut self, guid: [u8; 16]) -> Self {
        self.guid = Some(guid);
        self
    }
}

#[cfg(windows)]
mod win {
    use core::mem::{DropGuard, size_of};

    use crate::bindings::{
        GUID, HWND, NIF_GUID, NIF_ICON, NIF_MESSAGE, NIF_SHOWTIP, NIF_TIP, NIM_ADD, NIM_DELETE,
        NIM_MODIFY, NIM_SETVERSION, NOTIFYICON_VERSION_4, NOTIFYICONDATAW, RegisterWindowMessageW,
        Shell_NotifyIconW,
    };
    use crate::error::{Win32Error, Win32Result};
    use crate::raii::BorrowedIcon;
    use crate::wide::{to_wide_null, write_wide_truncating};

    use super::{TASKBAR_CREATED_MESSAGE_NAME, TrayIconConfig};

    /// Registers the `"TaskbarCreated"` broadcast message via `RegisterWindowMessageW`.
    ///
    /// When the Core Runner's hidden top-level window receives this message ID,
    /// it calls [`TrayIcon::recreate_after_taskbar_created`] so the tray icon
    /// survives `explorer.exe` restarts seamlessly.
    pub fn register_taskbar_created_message() -> Win32Result<u32> {
        let wide = to_wide_null("message_name", TASKBAR_CREATED_MESSAGE_NAME)?;
        // SAFETY: `wide` is a NUL-terminated UTF-16 string.
        let msg = unsafe { RegisterWindowMessageW(wide.as_ptr()) };
        if msg == 0 {
            return Err(Win32Error::last_os_error("RegisterWindowMessageW"));
        }
        Ok(msg)
    }

    /// RAII Windows 11 System Tray icon (`Shell_NotifyIconW` v4).
    ///
    /// Automatically invokes `NIM_DELETE` on [`Drop`] so no orphaned ghost icon
    /// lingers in the taskbar overflow area.
    #[derive(Debug)]
    pub struct TrayIcon {
        config: TrayIconConfig,
        icon: BorrowedIcon,
        registered: bool,
    }

    impl TrayIcon {
        /// Adds a `NOTIFYICON_VERSION_4` system tray icon with `icon`.
        ///
        /// If `NIM_SETVERSION` fails after `NIM_ADD`, automatically rolls back
        /// via `NIM_DELETE` using [`std::mem::DropGuard`].
        pub fn create(config: TrayIconConfig, icon: BorrowedIcon) -> Win32Result<Self> {
            let hwnd = config.owner_window.0 as usize as HWND;
            if hwnd.is_null() {
                return Err(Win32Error::InvalidParameter {
                    name: "owner_window",
                    reason: "tray icon owner WindowId must be a non-null HWND".to_owned(),
                });
            }
            if icon.as_raw().is_null() {
                return Err(Win32Error::InvalidParameter {
                    name: "icon",
                    reason: "tray icon handle must not be null".to_owned(),
                });
            }

            let mut tray = Self {
                config,
                icon,
                registered: false,
            };
            tray.add_and_set_version()?;
            Ok(tray)
        }

        /// Returns the active [`TrayIconConfig`].
        #[must_use]
        pub const fn config(&self) -> &TrayIconConfig {
            &self.config
        }

        /// Returns `true` if the tray icon is currently registered with Shell.
        #[must_use]
        pub const fn is_registered(&self) -> bool {
            self.registered
        }

        /// Updates the hover tooltip text via `Shell_NotifyIconW(NIM_MODIFY, ...)`.
        pub fn update_tooltip(&mut self, tooltip: impl Into<String>) -> Win32Result<()> {
            self.config.tooltip = tooltip.into();
            if !self.registered {
                return Ok(());
            }
            let mut data = self.build_base_data();
            data.uFlags |= (NIF_TIP | NIF_SHOWTIP) as u32;
            write_wide_truncating(&mut data.szTip, &self.config.tooltip);
            // SAFETY: `data` has valid `cbSize`, valid `hWnd`, and NUL-terminated `szTip`.
            let ok = unsafe { Shell_NotifyIconW(NIM_MODIFY as u32, &mut data) };
            if ok == 0 {
                return Err(Win32Error::last_os_error("Shell_NotifyIconW(NIM_MODIFY)"));
            }
            Ok(())
        }

        /// Updates the displayed icon handle via `Shell_NotifyIconW(NIM_MODIFY, ...)`.
        pub fn update_icon(&mut self, icon: BorrowedIcon) -> Win32Result<()> {
            if icon.as_raw().is_null() {
                return Err(Win32Error::InvalidParameter {
                    name: "icon",
                    reason: "tray icon handle must not be null".to_owned(),
                });
            }
            self.icon = icon;
            if !self.registered {
                return Ok(());
            }
            let mut data = self.build_base_data();
            data.uFlags |= NIF_ICON as u32;
            data.hIcon = self.icon.as_raw();
            // SAFETY: `data` has valid `cbSize`, `hWnd`, and non-null `hIcon`.
            let ok = unsafe { Shell_NotifyIconW(NIM_MODIFY as u32, &mut data) };
            if ok == 0 {
                return Err(Win32Error::last_os_error("Shell_NotifyIconW(NIM_MODIFY)"));
            }
            Ok(())
        }

        /// Re-adds the tray icon and restores `NOTIFYICON_VERSION_4` after
        /// receiving a `"TaskbarCreated"` broadcast (for example, when
        /// `explorer.exe` restarts).
        ///
        /// Performs a best-effort `NIM_DELETE` first so duplicate `TaskbarCreated`
        /// broadcasts (where the existing `(hWnd, uID)` icon was not destroyed by
        /// Shell) remain idempotent instead of failing `NIM_ADD` with `E_FAIL`.
        pub fn recreate_after_taskbar_created(&mut self) -> Win32Result<()> {
            let mut delete_data = self.build_base_data();
            // SAFETY: Best-effort removal of any lingering icon for `(hWnd, uID)`
            // before re-adding; harmless no-op if Explorer discarded all icons.
            unsafe {
                let _ = Shell_NotifyIconW(NIM_DELETE as u32, &mut delete_data);
            }
            self.registered = false;
            self.add_and_set_version()
        }

        /// Explicitly removes the tray icon (`NIM_DELETE`). Idempotent.
        pub fn remove(&mut self) -> Win32Result<()> {
            if !self.registered {
                return Ok(());
            }
            self.registered = false;
            let mut data = self.build_base_data();
            // SAFETY: `data` identifies an active tray icon owned by `self`.
            let ok = unsafe { Shell_NotifyIconW(NIM_DELETE as u32, &mut data) };
            if ok == 0 {
                return Err(Win32Error::last_os_error("Shell_NotifyIconW(NIM_DELETE)"));
            }
            Ok(())
        }

        fn add_and_set_version(&mut self) -> Win32Result<()> {
            let mut data = self.build_base_data();
            data.uFlags |= (NIF_MESSAGE | NIF_ICON | NIF_TIP | NIF_SHOWTIP) as u32;
            data.uCallbackMessage = self.config.callback_message;
            data.hIcon = self.icon.as_raw();
            write_wide_truncating(&mut data.szTip, &self.config.tooltip);

            // SAFETY: `data` is fully initialized with exact `cbSize` and valid fields.
            let added = unsafe { Shell_NotifyIconW(NIM_ADD as u32, &mut data) };
            if added == 0 {
                return Err(Win32Error::last_os_error("Shell_NotifyIconW(NIM_ADD)"));
            }

            let mut delete_data = self.build_base_data();
            let rollback = DropGuard::new((), |()| {
                // SAFETY: Rolls back the freshly added tray icon if `NIM_SETVERSION` fails.
                unsafe {
                    let _ = Shell_NotifyIconW(NIM_DELETE as u32, &mut delete_data);
                }
            });

            let mut version_data = self.build_base_data();
            version_data.Anonymous.uVersion = NOTIFYICON_VERSION_4 as u32;
            // SAFETY: `version_data` specifies `NOTIFYICON_VERSION_4` for the added icon.
            let versioned = unsafe { Shell_NotifyIconW(NIM_SETVERSION as u32, &mut version_data) };
            if versioned == 0 {
                return Err(Win32Error::last_os_error(
                    "Shell_NotifyIconW(NIM_SETVERSION)",
                ));
            }

            DropGuard::dismiss(rollback);
            self.registered = true;
            Ok(())
        }

        fn build_base_data(&self) -> NOTIFYICONDATAW {
            let mut data = NOTIFYICONDATAW {
                cbSize: size_of::<NOTIFYICONDATAW>() as u32,
                hWnd: self.config.owner_window.0 as usize as HWND,
                uID: self.config.id,
                ..NOTIFYICONDATAW::default()
            };
            if let Some(bytes) = self.config.guid {
                data.uFlags |= NIF_GUID as u32;
                data.guidItem = bytes_to_guid(bytes);
            }
            data
        }
    }

    impl Drop for TrayIcon {
        fn drop(&mut self) {
            let _ = self.remove();
        }
    }

    fn bytes_to_guid(b: [u8; 16]) -> GUID {
        GUID {
            data1: u32::from_be_bytes([b[0], b[1], b[2], b[3]]),
            data2: u16::from_be_bytes([b[4], b[5]]),
            data3: u16::from_be_bytes([b[6], b[7]]),
            data4: [b[8], b[9], b[10], b[11], b[12], b[13], b[14], b[15]],
        }
    }
}

#[cfg(windows)]
pub use win::{TrayIcon, register_taskbar_created_message};
