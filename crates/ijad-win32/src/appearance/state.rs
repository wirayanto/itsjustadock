//! Cross-platform OS appearance normalization, High Contrast palette decoding,
//! `WM_SETTINGCHANGE`/`WM_POWERBROADCAST` classification, and deduplicating
//! transition tracking (`docs/TECHNICAL_DESIGN.md` §4.1 & `docs/RESEARCH.md`
//! Topics 109 & 119).

use ijad_core::{HighContrastPalette, OsAppearanceState, ResolvedColorMode, Rgba8};

/// Per-user Windows Personalize Registry subkey (`AppsUseLightTheme`, `EnableTransparency`).
pub const PERSONALIZE_REGISTRY_SUBKEY: &str =
    r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize";

/// Per-user Windows DWM Registry subkey (`AccentColor`).
pub const DWM_REGISTRY_SUBKEY: &str = r"Software\Microsoft\Windows\DWM";

/// Default custom window message (`WM_APP + 2`) used by [`OsAppearanceListener`]
/// to wake the Core Runner's STA UI loop when WinRT appearance events fire.
pub const DEFAULT_APPEARANCE_WAKEUP_MESSAGE: u32 = 0x8002;

/// Win32 `HCF_HIGHCONTRASTON` (`0x0001`).
pub const WIN32_HCF_HIGHCONTRASTON: u32 = 0x0001;

/// Win32 `WM_SYSCOLORCHANGE` (`0x0015`).
pub const WIN32_WM_SYSCOLORCHANGE: u32 = 0x0015;
/// Win32 `WM_SETTINGCHANGE` (`0x001A`).
pub const WIN32_WM_SETTINGCHANGE: u32 = 0x001A;
/// Win32 `WM_POWERBROADCAST` (`0x0218`).
pub const WIN32_WM_POWERBROADCAST: u32 = 0x0218;
/// Win32 `WM_THEMECHANGED` (`0x031A`).
pub const WIN32_WM_THEMECHANGED: u32 = 0x031A;
/// Win32 `WM_DWMCOLORIZATIONCOLORCHANGED` (`0x0320`).
pub const WIN32_WM_DWMCOLORIZATIONCOLORCHANGED: u32 = 0x0320;
/// Win32 `PBT_POWERSETTINGCHANGE` (`0x8013`).
pub const WIN32_PBT_POWERSETTINGCHANGE: usize = 0x8013;

/// `GUID_POWER_SAVING_STATUS` (`{E00958C0-C213-4ACE-AC77-FECCED2EEEA5}`) fields
/// `(data1, data2, data3, data4)`.
pub const GUID_POWER_SAVING_STATUS_FIELDS: (u32, u16, u16, [u8; 8]) = (
    0xE009_58C0,
    0xC213,
    0x4ACE,
    [0xAC, 0x77, 0xFE, 0xCC, 0xED, 0x2E, 0xEE, 0xA5],
);

/// Default Windows 11 Fluent accent color fallback (`#0078D4`).
pub const DEFAULT_WINDOWS_ACCENT: Rgba8 = Rgba8::rgb(0x00, 0x78, 0xD4);

/// Raw Win32 `COLORREF` (`0x00BBGGRR`) values queried via `GetSysColor` when
/// Windows High Contrast (`SPI_GETHIGHCONTRAST`) is enabled.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct RawSysColors {
    /// `GetSysColor(COLOR_WINDOW)`.
    pub window_bg: u32,
    /// `GetSysColor(COLOR_WINDOWTEXT)`.
    pub window_text: u32,
    /// `GetSysColor(COLOR_HIGHLIGHT)`.
    pub highlight: u32,
    /// `GetSysColor(COLOR_HIGHLIGHTTEXT)`.
    pub highlight_text: u32,
    /// `GetSysColor(COLOR_WINDOWFRAME)`.
    pub border: u32,
}

/// Raw OS appearance, accessibility, and power inputs collected from WinRT
/// `UISettings`, Win32 `SystemParametersInfoW`/`GetSysColor`, `windows-registry`,
/// and `GetSystemPowerStatus`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct RawOsAppearanceInputs {
    /// RGB tuple from `UISettings::GetColorValue(UIColorType::Background)`.
    pub ui_background_rgb: Option<(u8, u8, u8)>,
    /// `HKCU\...\Themes\Personalize\AppsUseLightTheme` (`0` = Dark, non-zero = Light).
    pub registry_apps_use_light_theme: Option<u32>,
    /// RGBA color from `UISettings::GetColorValue(UIColorType::Accent)`.
    pub ui_accent_rgba: Option<Rgba8>,
    /// `HKCU\Software\Microsoft\Windows\DWM\AccentColor` (`0xAABBGGRR`).
    pub dwm_accent_abgr: Option<u32>,
    /// `HIGHCONTRASTW::dwFlags` from `SystemParametersInfoW(SPI_GETHIGHCONTRAST)`.
    pub high_contrast_flags: Option<u32>,
    /// Active OS `GetSysColor` palette (used when High Contrast is active).
    pub sys_colors: Option<RawSysColors>,
    /// `UISettings::AnimationsEnabled()` (`false` => Reduced Motion).
    pub ui_animations_enabled: Option<bool>,
    /// Fallback `SystemParametersInfoW(SPI_GETCLIENTAREAANIMATION)`.
    pub spi_client_area_animation: Option<bool>,
    /// `UISettings::AdvancedEffectsEnabled()` (`false` => Transparency OFF).
    pub ui_advanced_effects_enabled: Option<bool>,
    /// `HKCU\...\Themes\Personalize\EnableTransparency` (`0` => Transparency OFF).
    pub registry_enable_transparency: Option<u32>,
    /// `SYSTEM_POWER_STATUS::SystemStatusFlag` or `GUID_POWER_SAVING_STATUS` payload
    /// (`0` = OFF, non-zero = Battery / Energy Saver ON).
    pub battery_saver_flag: Option<u8>,
}

/// Source trigger that prompted an OS appearance re-query.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[repr(u32)]
pub enum AppearanceChangeReason {
    /// Initial startup snapshot.
    Initial = 0,
    /// WinRT `UISettings::ColorValuesChanged` (Dark/Light, Accent, or High Contrast).
    ColorValuesChanged = 1,
    /// WinRT `UISettings::AdvancedEffectsEnabledChanged` (Transparency Effects).
    AdvancedEffectsChanged = 2,
    /// WinRT `UISettings::AnimationsEnabledChanged` (Reduced Motion).
    AnimationsEnabledChanged = 3,
    /// Win32 `WM_SETTINGCHANGE` / `WM_THEMECHANGED` / `WM_SYSCOLORCHANGE`.
    SystemSettingsChanged = 4,
    /// Win32 `WM_DWMCOLORIZATIONCOLORCHANGED`.
    DwmColorizationChanged = 5,
    /// Win32 `WM_POWERBROADCAST` (`PBT_POWERSETTINGCHANGE` / `GUID_POWER_SAVING_STATUS`).
    PowerSavingStatusChanged = 6,
    /// Explicit caller-triggered refresh.
    ManualRefresh = 7,
}

impl AppearanceChangeReason {
    /// Decodes a `wparam` code posted to a wakeup `HWND` back into an
    /// [`AppearanceChangeReason`].
    #[must_use]
    pub const fn from_wakeup_code(code: usize) -> Self {
        match code {
            1 => Self::ColorValuesChanged,
            2 => Self::AdvancedEffectsChanged,
            3 => Self::AnimationsEnabledChanged,
            4 => Self::SystemSettingsChanged,
            5 => Self::DwmColorizationChanged,
            6 => Self::PowerSavingStatusChanged,
            7 => Self::ManualRefresh,
            _ => Self::Initial,
        }
    }

    /// Encodes this reason into a `wparam` code for `PostMessageW`.
    #[must_use]
    pub const fn as_wakeup_code(self) -> usize {
        self as usize
    }
}

/// Transition emitted by [`AppearanceTracker::update`] when the resolved
/// [`OsAppearanceState`] actually changed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct OsAppearanceChanged {
    /// Previous OS appearance snapshot.
    pub previous: OsAppearanceState,
    /// Newly resolved OS appearance snapshot.
    pub current: OsAppearanceState,
    /// OS notification source that triggered this change.
    pub reason: AppearanceChangeReason,
}

/// Relevant Win32 window message classified for OS appearance / power refreshes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum AppearanceWindowMessageKind {
    /// `WM_SETTINGCHANGE` (`0x001A`) — check `lparam` section string if provided.
    SettingChange,
    /// `WM_THEMECHANGED` (`0x031A`).
    ThemeChanged,
    /// `WM_SYSCOLORCHANGE` (`0x0015`).
    SysColorChanged,
    /// `WM_DWMCOLORIZATIONCOLORCHANGED` (`0x0320`).
    DwmColorizationChanged,
    /// `WM_POWERBROADCAST` (`0x0218`) with `wparam == PBT_POWERSETTINGCHANGE`.
    PowerSettingChanged,
}

/// Microsoft's documented Windows 10/11 `UISettings` light-background formula:
/// `5 * G + 2 * R + B > 8 * 128`.
///
/// Reference: Microsoft Learn *"Support dark and light themes in Win32 apps"*.
#[must_use]
pub const fn is_ui_color_light(r: u8, g: u8, b: u8) -> bool {
    let weighted = 5 * (g as u32) + 2 * (r as u32) + (b as u32);
    weighted > 8 * 128
}

/// Decodes a Win32 `COLORREF` (`0x00BBGGRR`) returned by `GetSysColor` into an
/// opaque [`Rgba8`].
#[must_use]
pub const fn rgba_from_colorref(colorref: u32) -> Rgba8 {
    let r = (colorref & 0xFF) as u8;
    let g = ((colorref >> 8) & 0xFF) as u8;
    let b = ((colorref >> 16) & 0xFF) as u8;
    Rgba8::rgb(r, g, b)
}

/// Decodes a Windows DWM `AccentColor` Registry `DWORD` (`0xAABBGGRR`) into an
/// opaque [`Rgba8`] suitable for theme accents.
#[must_use]
pub const fn rgba_from_abgr_accent(abgr: u32) -> Rgba8 {
    rgba_from_colorref(abgr)
}

/// Converts raw Win32 `GetSysColor` `COLORREF` values into [`HighContrastPalette`].
#[must_use]
pub const fn high_contrast_palette_from_sys_colors(raw: RawSysColors) -> HighContrastPalette {
    HighContrastPalette {
        window_bg: rgba_from_colorref(raw.window_bg),
        window_text: rgba_from_colorref(raw.window_text),
        highlight: rgba_from_colorref(raw.highlight),
        highlight_text: rgba_from_colorref(raw.highlight_text),
        border: rgba_from_colorref(raw.border),
    }
}

/// Resolves raw Windows 11 WinRT/Win32/Registry/Power inputs into a canonical
/// [`ijad_core::OsAppearanceState`] driving Layer 2 of the Flavour cascade.
///
/// Precedence rules:
/// - **Color Mode:** `UISettings::Background` luminance -> `AppsUseLightTheme` -> `Dark`.
/// - **Accent Color:** `UISettings::Accent` (opaque) -> `DWM\AccentColor` -> `#0078D4`.
/// - **High Contrast:** `(high_contrast_flags & HCF_HIGHCONTRASTON) != 0`;
///   populates `high_contrast_palette` strictly when enabled.
/// - **Reduced Motion:** `!UISettings::AnimationsEnabled` -> `!SPI_GETCLIENTAREAANIMATION` -> `false`.
/// - **Transparency Effects:** Disabled if **either** `EnableTransparency == 0`
///   or `UISettings::AdvancedEffectsEnabled == false` (`RESEARCH.md` Topic 119).
/// - **Battery Saver:** `battery_saver_flag != 0`.
#[must_use]
pub const fn resolve_os_appearance(inputs: &RawOsAppearanceInputs) -> OsAppearanceState {
    let color_mode = if let Some((r, g, b)) = inputs.ui_background_rgb {
        if is_ui_color_light(r, g, b) {
            ResolvedColorMode::Light
        } else {
            ResolvedColorMode::Dark
        }
    } else if let Some(light_flag) = inputs.registry_apps_use_light_theme {
        if light_flag != 0 {
            ResolvedColorMode::Light
        } else {
            ResolvedColorMode::Dark
        }
    } else {
        ResolvedColorMode::Dark
    };

    let accent_color = if let Some(c) = inputs.ui_accent_rgba {
        Rgba8::rgb(c.r, c.g, c.b)
    } else if let Some(abgr) = inputs.dwm_accent_abgr {
        rgba_from_abgr_accent(abgr)
    } else {
        DEFAULT_WINDOWS_ACCENT
    };

    let high_contrast = match inputs.high_contrast_flags {
        Some(flags) => (flags & WIN32_HCF_HIGHCONTRASTON) != 0,
        None => false,
    };

    let high_contrast_palette = if high_contrast {
        match inputs.sys_colors {
            Some(sys) => Some(high_contrast_palette_from_sys_colors(sys)),
            None => Some(HighContrastPalette {
                window_bg: Rgba8::rgb(0, 0, 0),
                window_text: Rgba8::rgb(255, 255, 255),
                highlight: Rgba8::rgb(255, 255, 0),
                highlight_text: Rgba8::rgb(0, 0, 0),
                border: Rgba8::rgb(255, 255, 255),
            }),
        }
    } else {
        None
    };

    let reduced_motion = if let Some(animations_enabled) = inputs.ui_animations_enabled {
        !animations_enabled
    } else if let Some(spi_anim) = inputs.spi_client_area_animation {
        !spi_anim
    } else {
        false
    };

    let reg_transparency_off = matches!(inputs.registry_enable_transparency, Some(0));
    let ui_effects_off = matches!(inputs.ui_advanced_effects_enabled, Some(false));
    let transparency_enabled = !(reg_transparency_off || ui_effects_off);

    let battery_saver = match inputs.battery_saver_flag {
        Some(flag) => flag != 0,
        None => false,
    };

    OsAppearanceState {
        color_mode,
        accent_color,
        high_contrast,
        high_contrast_palette,
        reduced_motion,
        transparency_enabled,
        battery_saver,
    }
}

/// Classifies a Win32 window message (`msg`, `wparam`) received by a hidden
/// top-level message window to determine whether it signals an OS appearance,
/// High Contrast, or Battery Saver change.
#[must_use]
pub const fn classify_appearance_window_message(
    msg: u32,
    wparam: usize,
) -> Option<AppearanceWindowMessageKind> {
    match msg {
        WIN32_WM_SETTINGCHANGE => Some(AppearanceWindowMessageKind::SettingChange),
        WIN32_WM_THEMECHANGED => Some(AppearanceWindowMessageKind::ThemeChanged),
        WIN32_WM_SYSCOLORCHANGE => Some(AppearanceWindowMessageKind::SysColorChanged),
        WIN32_WM_DWMCOLORIZATIONCOLORCHANGED => {
            Some(AppearanceWindowMessageKind::DwmColorizationChanged)
        }
        WIN32_WM_POWERBROADCAST if wparam == WIN32_PBT_POWERSETTINGCHANGE => {
            Some(AppearanceWindowMessageKind::PowerSettingChanged)
        }
        _ => None,
    }
}

/// Returns `true` if a `WM_SETTINGCHANGE` `lparam` section name is relevant to
/// theme, High Contrast, transparency, or reduced-motion state.
///
/// Passing `None` (a broadcast with null `lparam`) returns `true` so global
/// accessibility/policy broadcasts always refresh cleanly.
#[must_use]
pub fn is_relevant_setting_change_section(section: Option<&str>) -> bool {
    let Some(raw) = section else {
        return true;
    };
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return true;
    }
    trimmed.eq_ignore_ascii_case("ImmersiveColorSet")
        || trimmed.eq_ignore_ascii_case("WindowsThemeElement")
        || trimmed.eq_ignore_ascii_case("HighContrast")
        || trimmed.eq_ignore_ascii_case("VisualEffects")
        || trimmed.eq_ignore_ascii_case("Policy")
        || trimmed.eq_ignore_ascii_case("UserPreferencesMask")
}

/// Parses the `Data` payload slice of a `POWERBROADCAST_SETTING` message for
/// `GUID_POWER_SAVING_STATUS` into `Some(battery_saver_active)`.
///
/// Windows documents `GUID_POWER_SAVING_STATUS` as a 4-byte `DWORD` (`0` = OFF,
/// `1` = ON), while tolerating a 1-byte flag defensively.
#[must_use]
pub fn parse_power_saving_status_payload(data: &[u8]) -> Option<bool> {
    if data.len() >= 4 {
        let value = u32::from_le_bytes([data[0], data[1], data[2], data[3]]);
        Some(value != 0)
    } else if data.len() == 1 {
        Some(data[0] != 0)
    } else {
        None
    }
}

/// Stateful deduplicator tracking [`OsAppearanceState`] and emitting
/// [`OsAppearanceChanged`] only on genuine state transitions.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AppearanceTracker {
    current: OsAppearanceState,
}

impl AppearanceTracker {
    /// Initializes the tracker with `initial` OS appearance state.
    #[must_use]
    pub const fn new(initial: OsAppearanceState) -> Self {
        Self { current: initial }
    }

    /// Returns the most recently observed [`OsAppearanceState`].
    #[must_use]
    pub const fn current(&self) -> OsAppearanceState {
        self.current
    }

    /// Reconciles `next` against the stored state, returning
    /// `Some(OsAppearanceChanged)` strictly if any field changed.
    pub fn update(
        &mut self,
        next: OsAppearanceState,
        reason: AppearanceChangeReason,
    ) -> Option<OsAppearanceChanged> {
        if next == self.current {
            return None;
        }
        let previous = self.current;
        self.current = next;
        Some(OsAppearanceChanged {
            previous,
            current: next,
            reason,
        })
    }
}
