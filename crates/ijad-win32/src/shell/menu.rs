//! Declarative System Tray popup menu model, RAII `HMENU` popup runner, and
//! safe `ShellExecuteW` folder opener (`P0-09`, `PRD.md` `FR-CORE-03`).

/// Declarative entry inside a native Win32 System Tray popup menu.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TrayMenuItem {
    /// Clickable command item returning `id` when activated.
    Action {
        /// Non-zero application command identifier returned by `TrackPopupMenuEx`.
        id: u16,
        /// Localized menu text (from Project Fluent `.ftl` bundles).
        label: String,
        /// Displays a checkmark when `true`.
        checked: bool,
        /// Clickable when `true`, grayed/disabled when `false`.
        enabled: bool,
    },
    /// Nested submenu containing child [`TrayMenuItem`]s.
    Submenu {
        /// Localized submenu label.
        label: String,
        /// Clickable when `true`, grayed/disabled when `false`.
        enabled: bool,
        /// Child menu entries.
        items: Vec<TrayMenuItem>,
    },
    /// Horizontal divider line (`MF_SEPARATOR`).
    Separator,
}

impl TrayMenuItem {
    /// Creates an enabled, unchecked [`TrayMenuItem::Action`].
    #[must_use]
    pub fn action(id: u16, label: impl Into<String>) -> Self {
        Self::Action {
            id,
            label: label.into(),
            checked: false,
            enabled: true,
        }
    }

    /// Creates an enabled checkable [`TrayMenuItem::Action`].
    #[must_use]
    pub fn checkable(id: u16, label: impl Into<String>, checked: bool) -> Self {
        Self::Action {
            id,
            label: label.into(),
            checked,
            enabled: true,
        }
    }

    /// Creates an enabled [`TrayMenuItem::Submenu`].
    #[must_use]
    pub fn submenu(label: impl Into<String>, items: Vec<Self>) -> Self {
        Self::Submenu {
            label: label.into(),
            enabled: true,
            items,
        }
    }

    /// Returns the total number of action items recursively inside `items`.
    #[must_use]
    pub fn count_actions(items: &[Self]) -> usize {
        items
            .iter()
            .map(|item| match item {
                Self::Action { .. } => 1,
                Self::Submenu { items, .. } => Self::count_actions(items),
                Self::Separator => 0,
            })
            .sum()
    }
}

#[cfg(windows)]
mod win {
    use core::ptr::{null, null_mut};
    use std::path::Path;

    use ijad_core::WindowId;

    use crate::bindings::{
        AppendMenuW, CreatePopupMenu, DestroyMenu, GetCursorPos, HMENU, HWND, MF_CHECKED,
        MF_ENABLED, MF_GRAYED, MF_POPUP, MF_SEPARATOR, MF_STRING, MF_UNCHECKED, POINT,
        PostMessageW, SW_SHOWNORMAL, SetForegroundWindow, ShellExecuteW, TPM_BOTTOMALIGN,
        TPM_LEFTALIGN, TPM_NONOTIFY, TPM_RETURNCMD, TPM_RIGHTBUTTON, TrackPopupMenuEx, WM_NULL,
    };
    use crate::error::{Win32Error, Win32Result};
    use crate::wide::to_wide_null;

    use super::TrayMenuItem;

    /// RAII Win32 `HMENU` destroyed via `DestroyMenu` on [`Drop`].
    ///
    /// Submenus attached to a parent via `AppendMenuW(MF_POPUP, ...)` transfer
    /// ownership to the parent menu using [`Self::into_raw`] so they are never
    /// double-destroyed.
    #[derive(Debug)]
    pub struct OwnedMenu(HMENU);

    impl OwnedMenu {
        /// Creates an empty Win32 popup menu (`CreatePopupMenu`).
        pub fn create_popup() -> Win32Result<Self> {
            // SAFETY: `CreatePopupMenu` takes no arguments and returns a newly
            // owned `HMENU` or null on failure.
            let raw = unsafe { CreatePopupMenu() };
            if raw.is_null() {
                return Err(Win32Error::last_os_error("CreatePopupMenu"));
            }
            Ok(Self(raw))
        }

        /// Builds a complete popup menu tree from declarative [`TrayMenuItem`]s.
        pub fn from_items(items: &[TrayMenuItem]) -> Win32Result<Self> {
            let menu = Self::create_popup()?;
            for item in items {
                menu.append_item(item)?;
            }
            Ok(menu)
        }

        /// Returns the raw `HMENU` handle without transferring ownership.
        #[must_use]
        pub const fn as_raw(&self) -> HMENU {
            self.0
        }

        /// Transfers ownership of the raw `HMENU` to a parent menu (e.g., via
        /// `AppendMenuW(MF_POPUP, ...)`), preventing [`Drop`] from calling
        /// `DestroyMenu`.
        #[must_use]
        pub fn into_raw(self) -> HMENU {
            let raw = self.0;
            core::mem::forget(self);
            raw
        }

        fn append_item(&self, item: &TrayMenuItem) -> Win32Result<()> {
            match item {
                TrayMenuItem::Separator => {
                    // SAFETY: `self.0` is a valid owned `HMENU`; separator items
                    // ignore `uidnewitem` and `lpnewitem`.
                    let ok = unsafe { AppendMenuW(self.0, MF_SEPARATOR as u32, 0, null()) };
                    if ok == 0 {
                        return Err(Win32Error::last_os_error("AppendMenuW(MF_SEPARATOR)"));
                    }
                    Ok(())
                }
                TrayMenuItem::Action {
                    id,
                    label,
                    checked,
                    enabled,
                } => {
                    if *id == 0 {
                        return Err(Win32Error::InvalidParameter {
                            name: "menu_item.id",
                            reason: "tray menu action id must be non-zero".to_owned(),
                        });
                    }
                    let wide = to_wide_null("menu_item.label", label)?;
                    let mut flags = MF_STRING as u32;
                    flags |= if *checked {
                        MF_CHECKED as u32
                    } else {
                        MF_UNCHECKED as u32
                    };
                    flags |= if *enabled {
                        MF_ENABLED as u32
                    } else {
                        MF_GRAYED as u32
                    };

                    // SAFETY: `self.0` is a valid owned `HMENU` and `wide` is
                    // NUL-terminated UTF-16 valid for the duration of the call.
                    let ok = unsafe { AppendMenuW(self.0, flags, usize::from(*id), wide.as_ptr()) };
                    if ok == 0 {
                        return Err(Win32Error::last_os_error("AppendMenuW(MF_STRING)"));
                    }
                    Ok(())
                }
                TrayMenuItem::Submenu {
                    label,
                    enabled,
                    items,
                } => {
                    let child = Self::from_items(items)?;
                    let wide = to_wide_null("submenu.label", label)?;
                    let mut flags = (MF_STRING | MF_POPUP) as u32;
                    flags |= if *enabled {
                        MF_ENABLED as u32
                    } else {
                        MF_GRAYED as u32
                    };

                    let child_raw = child.as_raw();
                    // SAFETY: `self.0` and `child_raw` are valid owned popup
                    // menus; `wide` is NUL-terminated UTF-16. On success Windows
                    // takes ownership of `child_raw` inside `self.0`.
                    let ok =
                        unsafe { AppendMenuW(self.0, flags, child_raw as usize, wide.as_ptr()) };
                    if ok == 0 {
                        // `child` remains owned and is destroyed on drop.
                        return Err(Win32Error::last_os_error("AppendMenuW(MF_POPUP)"));
                    }
                    // Transfer ownership of `child` to parent menu `self.0`.
                    let _ = child.into_raw();
                    Ok(())
                }
            }
        }
    }

    impl Drop for OwnedMenu {
        fn drop(&mut self) {
            if !self.0.is_null() {
                // SAFETY: `OwnedMenu` exclusively owns `self.0` and destroys it
                // (along with any attached submenus) once on drop.
                unsafe {
                    let _ = DestroyMenu(self.0);
                }
                self.0 = null_mut();
            }
        }
    }

    /// Displays a localized native Win32 popup context menu anchored at
    /// `(anchor_x, anchor_y)` (or the live cursor position if both are `0`) and
    /// returns the chosen command `id`, or `None` if the menu was dismissed.
    ///
    /// Follows Microsoft's documented tray menu idiom (`SetForegroundWindow` ->
    /// `TrackPopupMenuEx(TPM_RETURNCMD | TPM_NONOTIFY)` -> `PostMessageW(WM_NULL)`).
    pub fn show_popup_menu(
        owner_window: WindowId,
        anchor_x: i32,
        anchor_y: i32,
        items: &[TrayMenuItem],
    ) -> Win32Result<Option<u16>> {
        let hwnd = owner_window.0 as usize as HWND;
        if hwnd.is_null() {
            return Err(Win32Error::InvalidParameter {
                name: "owner_window",
                reason: "popup menu owner HWND must not be null".to_owned(),
            });
        }

        let menu = OwnedMenu::from_items(items)?;

        let (x, y) = if anchor_x == 0 && anchor_y == 0 {
            let mut pt = POINT::default();
            // SAFETY: `pt` is a valid writable `POINT` out-parameter.
            let ok = unsafe { GetCursorPos(&mut pt) };
            if ok != 0 { (pt.x, pt.y) } else { (0, 0) }
        } else {
            (anchor_x, anchor_y)
        };

        // SAFETY: `hwnd` is the valid top-level owner window on this STA thread.
        unsafe {
            let _ = SetForegroundWindow(hwnd);
        }

        let flags =
            (TPM_RETURNCMD | TPM_NONOTIFY | TPM_RIGHTBUTTON | TPM_LEFTALIGN | TPM_BOTTOMALIGN)
                as u32;
        // SAFETY: `menu.as_raw()` is a live owned `HMENU`, `hwnd` is a valid
        // top-level window on this STA thread, and `lptpm` is null.
        let selected = unsafe { TrackPopupMenuEx(menu.as_raw(), flags, x, y, hwnd, null_mut()) };

        // Mandatory Windows Shell tray menu idiom so subsequent right-clicks
        // dismiss and re-open cleanly (KB135788).
        // SAFETY: `hwnd` is still valid; `WM_NULL` is a benign wake/noop message.
        unsafe {
            let _ = PostMessageW(hwnd, WM_NULL as u32, 0, 0);
        }

        if selected > 0 {
            u16::try_from(selected)
                .map(Some)
                .map_err(|_| Win32Error::InvalidParameter {
                    name: "menu_selection",
                    reason: format!("TrackPopupMenuEx returned out-of-range id {selected}"),
                })
        } else {
            Ok(None)
        }
    }

    /// Opens an existing local directory in Windows File Explorer via
    /// `ShellExecuteW(..., "open", path, ...)`.
    pub fn open_directory_in_explorer(path: &Path) -> Win32Result<()> {
        let path_str = path.to_str().ok_or_else(|| Win32Error::InvalidParameter {
            name: "path",
            reason: "directory path is not valid UTF-8".to_owned(),
        })?;
        let verb = to_wide_null("verb", "open")?;
        let target = to_wide_null("path", path_str)?;

        // SAFETY: `verb` and `target` are NUL-terminated UTF-16 strings;
        // `ShellExecuteW` returns an `HINSTANCE` value `> 32` on success.
        let result = unsafe {
            ShellExecuteW(
                null_mut(),
                verb.as_ptr(),
                target.as_ptr(),
                null(),
                null(),
                SW_SHOWNORMAL,
            )
        };
        let code = result as usize;
        if code <= 32 {
            return Err(Win32Error::from_win32_code("ShellExecuteW", code as u32));
        }
        Ok(())
    }
}

#[cfg(windows)]
pub use win::{OwnedMenu, open_directory_in_explorer, show_popup_menu};
