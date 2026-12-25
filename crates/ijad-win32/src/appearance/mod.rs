//! Reactive Windows 11 OS appearance, accessibility, and Battery Saver
//! monitoring (`P0-07`, `docs/TECHNICAL_DESIGN.md` §4.1 & `docs/RESEARCH.md`
//! Topics 109 & 119).

#[cfg(windows)]
pub mod listener;
pub mod state;

#[cfg(windows)]
pub use listener::{
    OsAppearanceListener, OwnedPowerNotify, decode_power_saving_broadcast, query_battery_saver,
    query_client_area_animation, query_high_contrast, query_os_appearance, query_raw_sys_colors,
    query_registry_appearance_hints,
};
pub use state::{
    AppearanceChangeReason, AppearanceTracker, AppearanceWindowMessageKind,
    DEFAULT_APPEARANCE_WAKEUP_MESSAGE, DEFAULT_WINDOWS_ACCENT, DWM_REGISTRY_SUBKEY,
    GUID_POWER_SAVING_STATUS_FIELDS, OsAppearanceChanged, PERSONALIZE_REGISTRY_SUBKEY,
    RawOsAppearanceInputs, RawSysColors, WIN32_HCF_HIGHCONTRASTON, WIN32_PBT_POWERSETTINGCHANGE,
    WIN32_WM_DWMCOLORIZATIONCOLORCHANGED, WIN32_WM_POWERBROADCAST, WIN32_WM_SETTINGCHANGE,
    WIN32_WM_SYSCOLORCHANGE, WIN32_WM_THEMECHANGED, classify_appearance_window_message,
    high_contrast_palette_from_sys_colors, is_relevant_setting_change_section, is_ui_color_light,
    parse_power_saving_status_payload, resolve_os_appearance, rgba_from_abgr_accent,
    rgba_from_colorref,
};
