//! Native Windows 11 reactive OS appearance, accessibility, and Battery Saver
//! queries & listener (`P0-07`, `docs/TECHNICAL_DESIGN.md` §4.1).
//!
//! Combines:
//! - WinRT `Windows.UI.ViewManagement.UISettings` (`ColorValuesChanged`,
//!   `AdvancedEffectsEnabledChanged`, `AnimationsEnabledChanged`,
//!   `GetColorValue(Background | Accent)`, `AnimationsEnabled`, `AdvancedEffectsEnabled`)
//! - Win32 `SystemParametersInfoW(SPI_GETHIGHCONTRAST | SPI_GETCLIENTAREAANIMATION)`
//!   and `GetSysColor` for mandatory High Contrast overrides
//! - `windows-registry 0.101` fallback for `EnableTransparency`, `AppsUseLightTheme`,
//!   and `DWM\AccentColor`
//! - Win32 `GetSystemPowerStatus` + RAII `RegisterPowerSettingNotification`
//!   (`GUID_POWER_SAVING_STATUS`) for reactive Battery / Energy Saver Eco Downgrade.

#![cfg(windows)]

use core::ffi::c_void;
use core::mem::size_of;
use core::ptr::null_mut;
use std::sync::Arc;

use ijad_core::{HighContrastPalette, OsAppearanceState, Rgba8, WindowId};
use windows_core::{EventRevoker, Interface};
use windows_registry::CURRENT_USER;

use crate::bindings::{
    BOOL, COLOR_HIGHLIGHT, COLOR_HIGHLIGHTTEXT, COLOR_WINDOW, COLOR_WINDOWFRAME, COLOR_WINDOWTEXT,
    DEVICE_NOTIFY_WINDOW_HANDLE, GUID_POWER_SAVING_STATUS, GetSysColor, GetSystemPowerStatus,
    HCF_HIGHCONTRASTON, HIGHCONTRASTW, HPOWERNOTIFY, HWND, POWERBROADCAST_SETTING, PostMessageW,
    RegisterPowerSettingNotification, SPI_GETCLIENTAREAANIMATION, SPI_GETHIGHCONTRAST,
    SYSTEM_POWER_STATUS, SystemParametersInfoW, UnregisterPowerSettingNotification,
};
use crate::error::{Win32Error, Win32Result};
use crate::raii::catch_ffi_panic;
use crate::winrt_bindings::{IUISettings3, IUISettings4, IUISettings6, UIColorType, UISettings};

use super::state::{
    AppearanceChangeReason, DWM_REGISTRY_SUBKEY, PERSONALIZE_REGISTRY_SUBKEY,
    RawOsAppearanceInputs, RawSysColors, high_contrast_palette_from_sys_colors,
    parse_power_saving_status_payload, resolve_os_appearance,
};

/// Queries Windows High Contrast mode via `SystemParametersInfoW(SPI_GETHIGHCONTRAST)`
/// and reads the active `GetSysColor` palette when enabled.
pub fn query_high_contrast() -> Win32Result<(bool, Option<HighContrastPalette>)> {
    let mut hc = HIGHCONTRASTW {
        cbSize: size_of::<HIGHCONTRASTW>() as u32,
        ..HIGHCONTRASTW::default()
    };

    // SAFETY: `hc` is properly sized with `cbSize = size_of::<HIGHCONTRASTW>()`.
    let ok = unsafe {
        SystemParametersInfoW(
            SPI_GETHIGHCONTRAST as u32,
            hc.cbSize,
            (&mut hc as *mut HIGHCONTRASTW).cast::<c_void>(),
            0,
        )
    };
    if ok == 0 {
        return Err(Win32Error::last_os_error(
            "SystemParametersInfoW(SPI_GETHIGHCONTRAST)",
        ));
    }

    let enabled = (hc.dwFlags & (HCF_HIGHCONTRASTON as u32)) != 0;
    if !enabled {
        return Ok((false, None));
    }

    let sys = query_raw_sys_colors();
    Ok((true, Some(high_contrast_palette_from_sys_colors(sys))))
}

/// Queries the current OS `GetSysColor` `COLORREF` palette for High Contrast mode.
#[must_use]
pub fn query_raw_sys_colors() -> RawSysColors {
    // SAFETY: `GetSysColor` takes predefined `COLOR_*` indices and has no memory
    // or lifetime preconditions.
    unsafe {
        RawSysColors {
            window_bg: GetSysColor(COLOR_WINDOW),
            window_text: GetSysColor(COLOR_WINDOWTEXT),
            highlight: GetSysColor(COLOR_HIGHLIGHT),
            highlight_text: GetSysColor(COLOR_HIGHLIGHTTEXT),
            border: GetSysColor(COLOR_WINDOWFRAME),
        }
    }
}

/// Queries Windows client-area animation preference via
/// `SystemParametersInfoW(SPI_GETCLIENTAREAANIMATION)`.
pub fn query_client_area_animation() -> Win32Result<bool> {
    let mut enabled: BOOL = 1;
    // SAFETY: `enabled` is a valid writable `BOOL` out-parameter.
    let ok = unsafe {
        SystemParametersInfoW(
            SPI_GETCLIENTAREAANIMATION as u32,
            0,
            (&mut enabled as *mut BOOL).cast::<c_void>(),
            0,
        )
    };
    if ok == 0 {
        return Err(Win32Error::last_os_error(
            "SystemParametersInfoW(SPI_GETCLIENTAREAANIMATION)",
        ));
    }
    Ok(enabled != 0)
}

/// Queries Windows Battery / Energy Saver status via `GetSystemPowerStatus`
/// (`SYSTEM_POWER_STATUS::SystemStatusFlag != 0`).
pub fn query_battery_saver() -> Win32Result<bool> {
    let mut status = SYSTEM_POWER_STATUS::default();
    // SAFETY: `status` is a valid writable `SYSTEM_POWER_STATUS` out-parameter.
    let ok = unsafe { GetSystemPowerStatus(&mut status) };
    if ok == 0 {
        return Err(Win32Error::last_os_error("GetSystemPowerStatus"));
    }
    Ok(status.SystemStatusFlag != 0)
}

/// Reads optional `HKCU` Personalize (`AppsUseLightTheme`, `EnableTransparency`)
/// and DWM (`AccentColor`) `DWORD` values via `windows-registry 0.101`.
#[must_use]
pub fn query_registry_appearance_hints() -> (Option<u32>, Option<u32>, Option<u32>) {
    let (apps_light, enable_transparency) = match CURRENT_USER.open(PERSONALIZE_REGISTRY_SUBKEY) {
        Ok(key) => (
            key.get_u32("AppsUseLightTheme").ok(),
            key.get_u32("EnableTransparency").ok(),
        ),
        Err(_) => (None, None),
    };

    let dwm_accent = CURRENT_USER
        .open(DWM_REGISTRY_SUBKEY)
        .ok()
        .and_then(|key| key.get_u32("AccentColor").ok());

    (apps_light, enable_transparency, dwm_accent)
}

/// Queries a complete reactive [`ijad_core::OsAppearanceState`] snapshot using
/// WinRT `UISettings`, `SPI_GETHIGHCONTRAST`, `GetSysColor`, `windows-registry`,
/// and `GetSystemPowerStatus`.
///
/// Gracefully degrades to Win32 + Registry fallbacks if WinRT `UISettings` is
/// unavailable in a minimal/headless environment, never panicking or unwrapping.
pub fn query_os_appearance() -> Win32Result<OsAppearanceState> {
    let mut inputs = RawOsAppearanceInputs::default();

    // 1. WinRT `UISettings` (Dark/Light background, Accent, AnimationsEnabled, AdvancedEffectsEnabled).
    if let Ok(ui) = UISettings::new() {
        if let Ok(anim) = ui.AnimationsEnabled() {
            inputs.ui_animations_enabled = Some(anim);
        }
        if let Ok(ui3) = ui.cast::<IUISettings3>() {
            if let Ok(bg) = ui3.GetColorValue(UIColorType::Background) {
                inputs.ui_background_rgb = Some((bg.r, bg.g, bg.b));
            }
            if let Ok(accent) = ui3.GetColorValue(UIColorType::Accent) {
                inputs.ui_accent_rgba = Some(Rgba8::rgba(accent.r, accent.g, accent.b, accent.a));
            }
        }
        if let Ok(ui4) = ui.cast::<IUISettings4>()
            && let Ok(adv) = ui4.AdvancedEffectsEnabled()
        {
            inputs.ui_advanced_effects_enabled = Some(adv);
        }
    }

    // 2. Registry Personalize & DWM hints (`AppsUseLightTheme`, `EnableTransparency`, `AccentColor`).
    let (apps_light, enable_transparency, dwm_accent) = query_registry_appearance_hints();
    inputs.registry_apps_use_light_theme = apps_light;
    inputs.registry_enable_transparency = enable_transparency;
    inputs.dwm_accent_abgr = dwm_accent;

    // 3. Win32 High Contrast (`SPI_GETHIGHCONTRAST`) + `GetSysColor`.
    let mut hc = HIGHCONTRASTW {
        cbSize: size_of::<HIGHCONTRASTW>() as u32,
        ..HIGHCONTRASTW::default()
    };
    // SAFETY: `hc` is sized with `cbSize = size_of::<HIGHCONTRASTW>()`.
    let hc_ok = unsafe {
        SystemParametersInfoW(
            SPI_GETHIGHCONTRAST as u32,
            hc.cbSize,
            (&mut hc as *mut HIGHCONTRASTW).cast::<c_void>(),
            0,
        )
    };
    if hc_ok != 0 {
        inputs.high_contrast_flags = Some(hc.dwFlags);
        if (hc.dwFlags & (HCF_HIGHCONTRASTON as u32)) != 0 {
            inputs.sys_colors = Some(query_raw_sys_colors());
        }
    }

    // 4. Win32 Reduced Motion fallback (`SPI_GETCLIENTAREAANIMATION`).
    if inputs.ui_animations_enabled.is_none()
        && let Ok(spi_anim) = query_client_area_animation()
    {
        inputs.spi_client_area_animation = Some(spi_anim);
    }

    // 5. Win32 Battery / Energy Saver (`GetSystemPowerStatus`).
    if let Ok(saver) = query_battery_saver() {
        inputs.battery_saver_flag = Some(u8::from(saver));
    }

    Ok(resolve_os_appearance(&inputs))
}

/// Decodes `lparam` from a `WM_POWERBROADCAST` (`wparam == PBT_POWERSETTINGCHANGE`)
/// message, returning `Some(battery_saver_active)` if the notification matches
/// `GUID_POWER_SAVING_STATUS`.
///
/// # Safety
///
/// `lparam` must be the exact non-null `LPARAM` pointer supplied by Windows to
/// `WndProc` while handling `WM_POWERBROADCAST` with `wparam == PBT_POWERSETTINGCHANGE`,
/// valid for a `POWERBROADCAST_SETTING` header followed by `DataLength` payload bytes.
#[must_use]
pub unsafe fn decode_power_saving_broadcast(lparam: isize) -> Option<bool> {
    if lparam == 0 {
        return None;
    }
    let ptr = lparam as *const POWERBROADCAST_SETTING;
    // SAFETY: Caller guarantees `lparam` points to a valid `POWERBROADCAST_SETTING`
    // struct supplied by Windows for `PBT_POWERSETTINGCHANGE`.
    let setting = unsafe { &*ptr };

    if setting.PowerSetting.data1 != GUID_POWER_SAVING_STATUS.data1
        || setting.PowerSetting.data2 != GUID_POWER_SAVING_STATUS.data2
        || setting.PowerSetting.data3 != GUID_POWER_SAVING_STATUS.data3
        || setting.PowerSetting.data4 != GUID_POWER_SAVING_STATUS.data4
    {
        return None;
    }

    let len = (setting.DataLength as usize).min(16);
    if len == 0 {
        return None;
    }

    // SAFETY: Windows allocates `POWERBROADCAST_SETTING` with `DataLength`
    // contiguous bytes starting at `setting.Data`.
    let data = unsafe { core::slice::from_raw_parts(setting.Data.as_ptr(), len) };
    parse_power_saving_status_payload(data)
}

/// RAII guard for a Win32 `HPOWERNOTIFY` registered via
/// `RegisterPowerSettingNotification`, automatically unregistered on [`Drop`].
#[derive(Debug)]
pub struct OwnedPowerNotify(HPOWERNOTIFY);

// SAFETY: `HPOWERNOTIFY` is a process-scoped registration handle that may be
// unregistered safely via `UnregisterPowerSettingNotification`.
unsafe impl Send for OwnedPowerNotify {}

impl OwnedPowerNotify {
    /// Registers `hwnd` to receive `WM_POWERBROADCAST` (`PBT_POWERSETTINGCHANGE`)
    /// notifications whenever Windows Battery / Energy Saver (`GUID_POWER_SAVING_STATUS`)
    /// toggles.
    pub fn register_power_saving_status(window: WindowId) -> Win32Result<Self> {
        let hwnd = window.0 as usize as HWND;
        if hwnd.is_null() {
            return Err(Win32Error::InvalidParameter {
                name: "window",
                reason: "power notification target WindowId must be a non-null HWND".to_owned(),
            });
        }

        // SAFETY: `hwnd` is a non-null window handle matching
        // `DEVICE_NOTIFY_WINDOW_HANDLE`, and `GUID_POWER_SAVING_STATUS` is a
        // valid static `GUID`.
        let raw = unsafe {
            RegisterPowerSettingNotification(
                hwnd.cast::<c_void>(),
                &GUID_POWER_SAVING_STATUS,
                DEVICE_NOTIFY_WINDOW_HANDLE as u32,
            )
        };
        if raw.is_null() {
            return Err(Win32Error::last_os_error(
                "RegisterPowerSettingNotification",
            ));
        }

        Ok(Self(raw))
    }

    /// Returns the underlying raw `HPOWERNOTIFY` handle.
    #[must_use]
    pub const fn as_raw(&self) -> HPOWERNOTIFY {
        self.0
    }
}

impl Drop for OwnedPowerNotify {
    fn drop(&mut self) {
        if !self.0.is_null() {
            // SAFETY: `self.0` was returned non-null by
            // `RegisterPowerSettingNotification` and is unregistered once on drop.
            unsafe {
                let _ = UnregisterPowerSettingNotification(self.0);
            }
            self.0 = null_mut();
        }
    }
}

/// Reactive Windows 11 OS appearance, accessibility, and Battery Saver listener.
///
/// Subscribes to:
/// - WinRT `UISettings::ColorValuesChanged` (Dark/Light, Accent, High Contrast)
/// - WinRT `UISettings::AdvancedEffectsEnabledChanged` (Transparency Effects)
/// - WinRT `UISettings::AnimationsEnabledChanged` (Reduced Motion)
/// - Win32 `RegisterPowerSettingNotification(GUID_POWER_SAVING_STATUS)` when a
///   target top-level `HWND` (such as [`crate::HiddenMessageWindow`]) is supplied.
///
/// Every WinRT callback is wrapped in [`catch_ffi_panic`], and every subscription
/// is revoked deterministically on [`Drop`] via `windows_core::EventRevoker` and
/// [`OwnedPowerNotify`].
pub struct OsAppearanceListener {
    // Field drop order is deliberate: revoke all WinRT event tokens before
    // dropping the `UISettings` instance and unregistering power notifications.
    color_values_revoker: Option<EventRevoker>,
    advanced_effects_revoker: Option<EventRevoker>,
    animations_enabled_revoker: Option<EventRevoker>,
    _ui_settings: Option<UISettings>,
    power_notify: Option<OwnedPowerNotify>,
    initial_state: OsAppearanceState,
}

impl core::fmt::Debug for OsAppearanceListener {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.debug_struct("OsAppearanceListener")
            .field(
                "has_color_values_hook",
                &self.color_values_revoker.is_some(),
            )
            .field(
                "has_advanced_effects_hook",
                &self.advanced_effects_revoker.is_some(),
            )
            .field(
                "has_animations_enabled_hook",
                &self.animations_enabled_revoker.is_some(),
            )
            .field("has_power_notify", &self.power_notify.is_some())
            .field("initial_state", &self.initial_state)
            .finish()
    }
}

impl OsAppearanceListener {
    /// Starts listening for reactive Windows 11 appearance and power changes,
    /// invoking `on_change` whenever a WinRT `UISettings` event fires.
    ///
    /// When `power_notify_window` is `Some(hwnd)`, also registers
    /// `GUID_POWER_SAVING_STATUS` notifications for that `HWND` (`WM_POWERBROADCAST`).
    pub fn start<F>(power_notify_window: Option<WindowId>, on_change: F) -> Win32Result<Self>
    where
        F: Fn(AppearanceChangeReason) + Send + Sync + 'static,
    {
        let power_notify = match power_notify_window {
            Some(win_id) => Some(OwnedPowerNotify::register_power_saving_status(win_id)?),
            None => None,
        };

        let shared_cb: Arc<dyn Fn(AppearanceChangeReason) + Send + Sync> = Arc::new(on_change);
        let mut color_values_revoker = None;
        let mut advanced_effects_revoker = None;
        let mut animations_enabled_revoker = None;

        let ui_settings = UISettings::new().ok();
        if let Some(ref ui) = ui_settings {
            if let Ok(ui3) = ui.cast::<IUISettings3>() {
                let cb = Arc::clone(&shared_cb);
                color_values_revoker = ui3
                    .ColorValuesChanged(move |_, _| {
                        catch_ffi_panic((), || {
                            cb(AppearanceChangeReason::ColorValuesChanged);
                        });
                    })
                    .ok();
            }

            if let Ok(ui4) = ui.cast::<IUISettings4>() {
                let cb = Arc::clone(&shared_cb);
                advanced_effects_revoker = ui4
                    .AdvancedEffectsEnabledChanged(move |_, _| {
                        catch_ffi_panic((), || {
                            cb(AppearanceChangeReason::AdvancedEffectsChanged);
                        });
                    })
                    .ok();
            }

            if let Ok(ui6) = ui.cast::<IUISettings6>() {
                let cb = Arc::clone(&shared_cb);
                animations_enabled_revoker = ui6
                    .AnimationsEnabledChanged(move |_, _| {
                        catch_ffi_panic((), || {
                            cb(AppearanceChangeReason::AnimationsEnabledChanged);
                        });
                    })
                    .ok();
            }
        }

        let initial_state = query_os_appearance()?;

        Ok(Self {
            color_values_revoker,
            advanced_effects_revoker,
            animations_enabled_revoker,
            _ui_settings: ui_settings,
            power_notify,
            initial_state,
        })
    }

    /// Convenience constructor wiring WinRT `UISettings` callbacks to post
    /// `wakeup_msg` (`PostMessageW`) to `notify_window` (with `wparam` set to
    /// [`AppearanceChangeReason::as_wakeup_code`]) and registering
    /// `GUID_POWER_SAVING_STATUS` on the same `notify_window`.
    pub fn start_with_wakeup(notify_window: WindowId, wakeup_msg: u32) -> Win32Result<Self> {
        let raw_hwnd = notify_window.0 as usize;
        if raw_hwnd == 0 {
            return Err(Win32Error::InvalidParameter {
                name: "notify_window",
                reason: "appearance wakeup window handle must not be null".to_owned(),
            });
        }

        Self::start(Some(notify_window), move |reason| {
            // SAFETY: `raw_hwnd` was validated non-null on registration;
            // `PostMessageW` is thread-safe and returns 0 cleanly if the window
            // has already been destroyed.
            unsafe {
                let _ = PostMessageW(raw_hwnd as HWND, wakeup_msg, reason.as_wakeup_code(), 0);
            }
        })
    }

    /// Returns the initial [`OsAppearanceState`] captured when the listener started.
    #[must_use]
    pub const fn initial_state(&self) -> OsAppearanceState {
        self.initial_state
    }

    /// Returns `true` if `UISettings::ColorValuesChanged` is actively subscribed.
    #[must_use]
    pub const fn has_color_values_subscription(&self) -> bool {
        self.color_values_revoker.is_some()
    }

    /// Returns `true` if `GUID_POWER_SAVING_STATUS` power-setting notifications
    /// are actively registered.
    #[must_use]
    pub const fn has_power_saving_subscription(&self) -> bool {
        self.power_notify.is_some()
    }

    /// Returns the count of active WinRT `UISettings` event revokers (`0..=3`).
    #[must_use]
    pub const fn active_winrt_subscription_count(&self) -> usize {
        self.color_values_revoker.is_some() as usize
            + self.advanced_effects_revoker.is_some() as usize
            + self.animations_enabled_revoker.is_some() as usize
    }
}
