//! Global zero-hook hotkey registration (`RegisterHotKey` / `UnregisterHotKey`)
//! with deterministic conflict detection (`AGENTS.md` §4.2 & `BUILD_PLAN.md` P0-06).
//!
//! Translates [`ijad_core::HotkeyBinding`] chords into Win32 `MOD_* | MOD_NOREPEAT`
//! and Virtual-Key (`VK_*`) codes, manages RAII unregistration on [`Drop`], and
//! reports OS-level `ERROR_HOTKEY_ALREADY_REGISTERED` (`1409`) as structured
//! [`ijad_ipc::HotkeyConflict`] diagnostics for the Settings UI.

use ijad_core::HotkeyBinding;
use ijad_ipc::HotkeyConflict;

use crate::error::{Win32Error, Win32Result};

/// Win32 `MOD_ALT` (`0x0001`).
pub const WIN32_MOD_ALT: u32 = 0x0001;
/// Win32 `MOD_CONTROL` (`0x0002`).
pub const WIN32_MOD_CONTROL: u32 = 0x0002;
/// Win32 `MOD_SHIFT` (`0x0004`).
pub const WIN32_MOD_SHIFT: u32 = 0x0004;
/// Win32 `MOD_WIN` (`0x0008`).
pub const WIN32_MOD_WIN: u32 = 0x0008;
/// Win32 `MOD_NOREPEAT` (`0x4000`) — prevents key-repeat spam while holding a chord.
pub const WIN32_MOD_NOREPEAT: u32 = 0x4000;

/// Translated Win32 `RegisterHotKey` modifier flags and Virtual-Key code.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Win32HotkeyChord {
    /// Bitmask of `MOD_ALT`, `MOD_CONTROL`, `MOD_SHIFT`, `MOD_WIN`, and `MOD_NOREPEAT`.
    pub modifiers: u32,
    /// Win32 Virtual-Key code (`VK_*`).
    pub vk: u32,
}

/// Structured conflict metadata captured when a hotkey chord cannot be claimed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HotkeyConflictInfo {
    /// Application-assigned hotkey ID passed to `RegisterHotKey`.
    pub id: i32,
    /// Logical hotkey action identifier (e.g., `"toggle_dock"`, `"quick_hide_zones"`).
    pub action: String,
    /// Parsed hotkey binding that conflicted.
    pub binding: HotkeyBinding,
    /// Translated Win32 modifier/VK chord.
    pub chord: Win32HotkeyChord,
    /// Human-readable conflict reason.
    pub reason: String,
}

impl HotkeyConflictInfo {
    /// Converts this conflict into an [`ijad_ipc::HotkeyConflict`] suitable for
    /// [`ijad_ipc::StateSnapshot`] and [`ijad_ipc::IpcEvent::HotkeyConflict`].
    #[must_use]
    pub fn to_ipc_conflict(&self) -> HotkeyConflict {
        HotkeyConflict {
            action: self.action.clone(),
            binding: self.binding.to_string(),
            reason: self.reason.clone(),
        }
    }
}

/// Translates a validated [`HotkeyBinding`] into Win32 `RegisterHotKey`
/// `(fsModifiers, vk)` parameters (always including `MOD_NOREPEAT`).
pub fn translate_hotkey_binding(binding: &HotkeyBinding) -> Win32Result<Win32HotkeyChord> {
    if !binding.modifiers.any() {
        return Err(Win32Error::InvalidParameter {
            name: "hotkey",
            reason: "global hotkey requires at least one modifier key".to_owned(),
        });
    }

    let mut modifiers = WIN32_MOD_NOREPEAT;
    if binding.modifiers.alt {
        modifiers |= WIN32_MOD_ALT;
    }
    if binding.modifiers.ctrl {
        modifiers |= WIN32_MOD_CONTROL;
    }
    if binding.modifiers.shift {
        modifiers |= WIN32_MOD_SHIFT;
    }
    if binding.modifiers.win {
        modifiers |= WIN32_MOD_WIN;
    }

    let vk = map_key_name_to_vk(&binding.key).ok_or_else(|| Win32Error::UnsupportedHotkeyKey {
        key: binding.key.clone(),
    })?;

    Ok(Win32HotkeyChord { modifiers, vk })
}

/// Maps a normalized [`HotkeyBinding::key`] token into its Win32 Virtual-Key
/// (`VK_*`) code.
#[must_use]
pub fn map_key_name_to_vk(key: &str) -> Option<u32> {
    let trimmed = key.trim();
    if trimmed.len() == 1 {
        let b = trimmed.as_bytes()[0].to_ascii_uppercase();
        if b.is_ascii_uppercase() || b.is_ascii_digit() {
            return Some(u32::from(b));
        }
    }

    let lower = trimmed.to_ascii_lowercase();
    if let Some(num_str) = lower.strip_prefix('f')
        && let Ok(n) = num_str.parse::<u32>()
        && (1..=24).contains(&n)
    {
        return Some(0x6F + n); // VK_F1 (0x70) .. VK_F24 (0x87)
    }

    match lower.as_str() {
        "comma" | "," => Some(0xBC),                        // VK_OEM_COMMA
        "period" | "." => Some(0xBE),                       // VK_OEM_PERIOD
        "minus" | "-" => Some(0xBD),                        // VK_OEM_MINUS
        "equals" | "plus" | "=" | "+" => Some(0xBB),        // VK_OEM_PLUS
        "semicolon" | ";" => Some(0xBA),                    // VK_OEM_1
        "slash" | "/" => Some(0xBF),                        // VK_OEM_2
        "grave" | "backtick" | "tilde" | "`" => Some(0xC0), // VK_OEM_3
        "lbracket" | "[" => Some(0xDB),                     // VK_OEM_4
        "backslash" | "\\" => Some(0xDC),                   // VK_OEM_5
        "rbracket" | "]" => Some(0xDD),                     // VK_OEM_6
        "quote" | "apostrophe" | "'" => Some(0xDE),         // VK_OEM_7
        "space" => Some(0x20),                              // VK_SPACE
        "tab" => Some(0x09),                                // VK_TAB
        "enter" | "return" => Some(0x0D),                   // VK_RETURN
        "escape" | "esc" => Some(0x1B),                     // VK_ESCAPE
        "backspace" => Some(0x08),                          // VK_BACK
        "delete" | "del" => Some(0x2E),                     // VK_DELETE
        "insert" | "ins" => Some(0x2D),                     // VK_INSERT
        "home" => Some(0x24),                               // VK_HOME
        "end" => Some(0x23),                                // VK_END
        "pageup" | "pgup" => Some(0x21),                    // VK_PRIOR
        "pagedown" | "pgdn" => Some(0x22),                  // VK_NEXT
        "left" => Some(0x25),                               // VK_LEFT
        "up" => Some(0x26),                                 // VK_UP
        "right" => Some(0x27),                              // VK_RIGHT
        "down" => Some(0x28),                               // VK_DOWN
        _ => None,
    }
}

#[cfg(windows)]
mod win {
    use core::ptr::null_mut;
    use std::collections::BTreeMap;

    use ijad_core::{HotkeyBinding, WindowId};
    use ijad_ipc::HotkeyConflict;

    use crate::bindings::{
        ERROR_HOTKEY_ALREADY_REGISTERED, GetLastError, HWND, RegisterHotKey, UnregisterHotKey,
    };
    use crate::error::{Win32Error, Win32Result};

    use super::{HotkeyConflictInfo, Win32HotkeyChord, translate_hotkey_binding};

    /// Outcome of attempting to register a single global Win32 hotkey.
    #[derive(Debug)]
    pub enum HotkeyRegistration {
        /// Hotkey was registered cleanly and is owned by the returned RAII guard.
        Registered(RegisteredHotkey),
        /// Chord was already claimed (`ERROR_HOTKEY_ALREADY_REGISTERED` or intra-app duplicate).
        Conflict(HotkeyConflictInfo),
    }

    impl HotkeyRegistration {
        /// Returns `true` if registration succeeded without conflict.
        #[must_use]
        pub const fn is_registered(&self) -> bool {
            matches!(self, Self::Registered(_))
        }

        /// Returns `true` if the hotkey conflicted with an existing registration.
        #[must_use]
        pub const fn is_conflict(&self) -> bool {
            matches!(self, Self::Conflict(_))
        }
    }

    /// Outcome returned by [`HotkeyRegistry::register_binding`].
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub enum RegistryInsertStatus {
        /// Hotkey is active inside the registry.
        Registered,
        /// Hotkey conflicted and was recorded in [`HotkeyRegistry::conflicts`].
        Conflict(HotkeyConflictInfo),
    }

    /// RAII guard for a single Win32 `RegisterHotKey` registration.
    ///
    /// Automatically invokes `UnregisterHotKey` when dropped.
    #[derive(Debug)]
    pub struct RegisteredHotkey {
        hwnd: HWND,
        id: i32,
        action: String,
        binding: HotkeyBinding,
        chord: Win32HotkeyChord,
    }

    impl RegisteredHotkey {
        /// Registers a global hotkey on `owner_window` (`None` binds to the
        /// calling thread's message queue).
        ///
        /// Returns [`HotkeyRegistration::Conflict`] rather than an error when
        /// Windows reports `ERROR_HOTKEY_ALREADY_REGISTERED` (`1409`).
        pub fn register(
            owner_window: Option<WindowId>,
            id: i32,
            action: impl Into<String>,
            binding: HotkeyBinding,
        ) -> Win32Result<HotkeyRegistration> {
            let chord = translate_hotkey_binding(&binding)?;
            let hwnd = owner_window.map_or(null_mut(), |w| w.0 as usize as HWND);
            let action = action.into();

            // SAFETY: `hwnd` is either null (thread-owned hotkey) or a valid HWND
            // on the calling thread; `chord.modifiers` and `chord.vk` are validated.
            let ok = unsafe { RegisterHotKey(hwnd, id, chord.modifiers, chord.vk) };
            if ok != 0 {
                return Ok(HotkeyRegistration::Registered(Self {
                    hwnd,
                    id,
                    action,
                    binding,
                    chord,
                }));
            }

            // SAFETY: Reads calling thread's Win32 last-error code.
            let err_code = unsafe { GetLastError() };
            if err_code == ERROR_HOTKEY_ALREADY_REGISTERED as u32 {
                return Ok(HotkeyRegistration::Conflict(HotkeyConflictInfo {
                    id,
                    action,
                    binding,
                    chord,
                    reason: "hotkey chord is already registered by another application or window"
                        .to_owned(),
                }));
            }

            Err(Win32Error::from_win32_code("RegisterHotKey", err_code))
        }

        /// Returns the numeric Win32 hotkey ID delivered in `WM_HOTKEY`'s `wParam`.
        #[must_use]
        pub const fn id(&self) -> i32 {
            self.id
        }

        /// Returns the logical hotkey action name (e.g., `"toggle_dock"`).
        #[must_use]
        pub fn action(&self) -> &str {
            &self.action
        }

        /// Returns the parsed [`HotkeyBinding`].
        #[must_use]
        pub const fn binding(&self) -> &HotkeyBinding {
            &self.binding
        }

        /// Returns the translated Win32 `(fsModifiers, vk)` chord.
        #[must_use]
        pub const fn chord(&self) -> Win32HotkeyChord {
            self.chord
        }
    }

    impl Drop for RegisteredHotkey {
        fn drop(&mut self) {
            // SAFETY: `self` exclusively owns `(self.hwnd, self.id)` from a
            // successful `RegisterHotKey` call on this thread.
            unsafe {
                let _ = UnregisterHotKey(self.hwnd, self.id);
            }
        }
    }

    /// Manages a set of global [`RegisteredHotkey`] entries for one owner window
    /// (or thread), detecting both intra-app duplicates and OS-level conflicts.
    #[derive(Debug)]
    pub struct HotkeyRegistry {
        owner_window: Option<WindowId>,
        registered: BTreeMap<i32, RegisteredHotkey>,
        conflicts: Vec<HotkeyConflictInfo>,
    }

    impl HotkeyRegistry {
        /// Creates a new registry targeting `owner_window` (`None` = calling thread).
        #[must_use]
        pub const fn new(owner_window: Option<WindowId>) -> Self {
            Self {
                owner_window,
                registered: BTreeMap::new(),
                conflicts: Vec::new(),
            }
        }

        /// Parses `chord_str` via [`HotkeyBinding::parse`] and registers it.
        pub fn register_chord(
            &mut self,
            id: i32,
            action: impl Into<String>,
            chord_str: &str,
        ) -> Win32Result<RegistryInsertStatus> {
            let binding = HotkeyBinding::parse(chord_str)?;
            self.register_binding(id, action, binding)
        }

        /// Registers `binding` under `id`, replacing any previous registration
        /// with the same `id` and recording any intra-app or OS-level conflict.
        pub fn register_binding(
            &mut self,
            id: i32,
            action: impl Into<String>,
            binding: HotkeyBinding,
        ) -> Win32Result<RegistryInsertStatus> {
            // Drop any existing registration/conflict for this `id` first so rebinding is atomic.
            let _ = self.unregister(id);

            let action = action.into();
            let chord = translate_hotkey_binding(&binding)?;

            // Detect duplicate chord already owned by another action in this registry.
            if let Some(existing) = self.registered.values().find(|entry| entry.chord == chord) {
                let conflict = HotkeyConflictInfo {
                    id,
                    action,
                    binding,
                    chord,
                    reason: format!(
                        "chord duplicates another ItsJustADock action `{}`",
                        existing.action
                    ),
                };
                self.conflicts.push(conflict.clone());
                return Ok(RegistryInsertStatus::Conflict(conflict));
            }

            match RegisteredHotkey::register(self.owner_window, id, action, binding)? {
                HotkeyRegistration::Registered(guard) => {
                    self.registered.insert(id, guard);
                    Ok(RegistryInsertStatus::Registered)
                }
                HotkeyRegistration::Conflict(conflict) => {
                    self.conflicts.push(conflict.clone());
                    Ok(RegistryInsertStatus::Conflict(conflict))
                }
            }
        }

        /// Unregisters the hotkey with `id` (if active) and clears any recorded
        /// conflict for `id`.
        pub fn unregister(&mut self, id: i32) -> bool {
            self.conflicts.retain(|c| c.id != id);
            self.registered.remove(&id).is_some()
        }

        /// Unregisters every active hotkey and clears all conflict diagnostics.
        pub fn unregister_all(&mut self) {
            self.registered.clear();
            self.conflicts.clear();
        }

        /// Returns the number of currently active OS-registered hotkeys.
        #[must_use]
        pub fn active_count(&self) -> usize {
            self.registered.len()
        }

        /// Looks up the logical action name for a `WM_HOTKEY` `wParam` ID.
        #[must_use]
        pub fn action_for_id(&self, id: i32) -> Option<&str> {
            self.registered.get(&id).map(RegisteredHotkey::action)
        }

        /// Returns all currently recorded conflict records.
        #[must_use]
        pub fn conflicts(&self) -> &[HotkeyConflictInfo] {
            &self.conflicts
        }

        /// Exports all recorded conflicts as [`ijad_ipc::HotkeyConflict`] payloads
        /// for `StateSnapshot` and `IpcEvent::HotkeyConflict`.
        #[must_use]
        pub fn ipc_conflicts(&self) -> Vec<HotkeyConflict> {
            self.conflicts
                .iter()
                .map(HotkeyConflictInfo::to_ipc_conflict)
                .collect()
        }
    }
}

#[cfg(windows)]
pub use win::{HotkeyRegistration, HotkeyRegistry, RegisteredHotkey, RegistryInsertStatus};
