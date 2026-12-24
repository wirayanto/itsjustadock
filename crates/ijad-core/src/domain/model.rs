//! Core domain identifiers, OS appearance state, virtual desktop pinning,
//! OneDrive anti-hydration attributes, and hotkey bindings.

use std::fmt;

use serde::{Deserialize, Serialize};

use crate::domain::error::{CoreError, CoreResult};
use crate::math::color::Rgba8;

/// Top-level feature modules orchestrated lazily by the Core Runner.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ModuleKind {
    /// Multi-monitor floating / AppBar Dock.
    Dock,
    /// Out-of-process Desktop Zones and Folder Portals.
    Zones,
    /// Built-in and sandboxed Luau Desktop Widgets.
    Widgets,
}

/// Strongly-typed identifier for a Multi-HIG Desktop Flavour (`fluent`,
/// `glass`, `adwaita`, `breeze`, or a validated custom `.ijadflavour` slug).
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct FlavourId(String);

impl FlavourId {
    /// Built-in Windows 11 Fluent 2 flavour identifier.
    pub const FLUENT: &'static str = "fluent";
    /// Built-in translucent squircle Glass flavour identifier.
    pub const GLASS: &'static str = "glass";
    /// Built-in calm matte Adwaita flavour identifier.
    pub const ADWAITA: &'static str = "adwaita";
    /// Built-in crisp frosted Breeze flavour identifier.
    pub const BREEZE: &'static str = "breeze";

    /// Creates a validated `FlavourId` (`[a-z0-9][a-z0-9_-]{0,63}`).
    pub fn new(raw: impl AsRef<str>) -> CoreResult<Self> {
        let slug = raw.as_ref().trim().to_ascii_lowercase();
        if slug.is_empty() || slug.len() > 64 {
            return Err(CoreError::InvalidParameter {
                name: "flavour_id",
                reason: "flavour ID must be 1..=64 ASCII slug characters".to_owned(),
            });
        }
        let mut chars = slug.chars();
        let first_ok = chars
            .next()
            .is_some_and(|c| c.is_ascii_lowercase() || c.is_ascii_digit());
        let rest_ok =
            chars.all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-' || c == '_');
        if !first_ok || !rest_ok {
            return Err(CoreError::InvalidParameter {
                name: "flavour_id",
                reason: format!("invalid flavour slug `{slug}`"),
            });
        }
        Ok(Self(slug))
    }

    /// Returns the built-in `fluent` flavour identifier.
    #[must_use]
    pub fn fluent() -> Self {
        Self(Self::FLUENT.to_owned())
    }

    /// Returns the built-in `glass` flavour identifier.
    #[must_use]
    pub fn glass() -> Self {
        Self(Self::GLASS.to_owned())
    }

    /// Returns the built-in `adwaita` flavour identifier.
    #[must_use]
    pub fn adwaita() -> Self {
        Self(Self::ADWAITA.to_owned())
    }

    /// Returns the built-in `breeze` flavour identifier.
    #[must_use]
    pub fn breeze() -> Self {
        Self(Self::BREEZE.to_owned())
    }

    /// Returns the normalized slug string.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// Returns `true` if this ID refers to one of the 4 official built-in flavours.
    #[must_use]
    pub fn is_builtin(&self) -> bool {
        matches!(
            self.0.as_str(),
            Self::FLUENT | Self::GLASS | Self::ADWAITA | Self::BREEZE
        )
    }
}

impl Default for FlavourId {
    fn default() -> Self {
        Self::fluent()
    }
}

impl fmt::Display for FlavourId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

/// User-configured theme color mode preference.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ColorMode {
    /// Follow Windows dark/light system theme.
    #[default]
    Auto,
    /// Force dark mode.
    Dark,
    /// Force light mode.
    Light,
}

/// Concrete light/dark mode resolved after combining user preference and OS state.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ResolvedColorMode {
    /// Dark palette active.
    #[default]
    Dark,
    /// Light palette active.
    Light,
}

impl ColorMode {
    /// Resolves `Auto` against the current OS color mode.
    #[must_use]
    pub const fn resolve(self, os_mode: ResolvedColorMode) -> ResolvedColorMode {
        match self {
            Self::Auto => os_mode,
            Self::Dark => ResolvedColorMode::Dark,
            Self::Light => ResolvedColorMode::Light,
        }
    }
}

/// Policy for selecting the active accent color.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(tag = "kind", content = "color", rename_all = "snake_case")]
pub enum AccentSource {
    /// Sync to the active Windows 11 system accent color.
    #[default]
    FollowWindows,
    /// Use the active Flavour's native HIG accent color.
    FlavourNative,
    /// Use an explicit user-picked RGBA accent color.
    Custom(Rgba8),
}

/// System palette overrides queried via `GetSysColor` when Windows High Contrast
/// (`SPI_GETHIGHCONTRAST`) is enabled.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct HighContrastPalette {
    /// Solid window background (`COLOR_WINDOW`).
    pub window_bg: Rgba8,
    /// Primary foreground text (`COLOR_WINDOWTEXT`).
    pub window_text: Rgba8,
    /// Selected/highlight background (`COLOR_HIGHLIGHT`).
    pub highlight: Rgba8,
    /// Text rendered over highlight background (`COLOR_HIGHLIGHTTEXT`).
    pub highlight_text: Rgba8,
    /// High-contrast 2 DIP border (`COLOR_WINDOWFRAME` / `COLOR_BTNTEXT`).
    pub border: Rgba8,
}

impl Default for HighContrastPalette {
    fn default() -> Self {
        // Default WCAG AAA high-contrast dark fallback.
        Self {
            window_bg: Rgba8::rgb(0, 0, 0),
            window_text: Rgba8::rgb(255, 255, 255),
            highlight: Rgba8::rgb(255, 255, 0),
            highlight_text: Rgba8::rgb(0, 0, 0),
            border: Rgba8::rgb(255, 255, 255),
        }
    }
}

/// Snapshot of reactive Windows 11 appearance, accessibility, and power flags
/// driving Layer 2 of the Flavour token cascade.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct OsAppearanceState {
    /// Active OS dark/light mode (`UISettings`).
    pub color_mode: ResolvedColorMode,
    /// Active Windows accent color (`UISettings::GetColorValue(Accent)`).
    pub accent_color: Rgba8,
    /// Windows High Contrast mode (`SPI_GETHIGHCONTRAST`).
    pub high_contrast: bool,
    /// OS system colors active while `high_contrast` is `true`.
    pub high_contrast_palette: Option<HighContrastPalette>,
    /// OS Reduced Motion preference (`!UISettings::AnimationsEnabled`).
    pub reduced_motion: bool,
    /// OS Transparency Effects preference (`EnableTransparency != 0`).
    pub transparency_enabled: bool,
    /// Windows Battery / Energy Saver active (`GUID_POWER_SAVING_STATUS`).
    pub battery_saver: bool,
}

impl Default for OsAppearanceState {
    fn default() -> Self {
        Self {
            color_mode: ResolvedColorMode::Dark,
            accent_color: Rgba8::rgb(0x00, 0x78, 0xD4),
            high_contrast: false,
            high_contrast_palette: None,
            reduced_motion: false,
            transparency_enabled: true,
            battery_saver: false,
        }
    }
}

/// Layering and auto-hide strategy for an individual Dock instance.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DockLayerMode {
    /// Always floating above normal windows (`WS_EX_TOPMOST`).
    Floating,
    /// Floating topmost that auto-hides whenever a window overlaps its bounds.
    #[default]
    Intellihide,
    /// Reserves screen edge work-area via `SHAppBarMessage`.
    AppBar,
    /// Anchored at `HWND_BOTTOM` alongside Desktop Zones and Widgets.
    DesktopOnly,
}

/// Strongly-typed identifier for a configured Dock (`[[docks]]`).
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct DockId(pub String);

/// Strongly-typed identifier for a Desktop Zone or Folder Portal.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct ZoneId(pub String);

/// Strongly-typed identifier for a built-in or Luau Widget instance.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct WidgetId(pub String);

/// Opaque cross-platform window identifier (wraps a Win32 `HWND` at the OS
/// boundary without exposing `windows-rs` types into pure-logic crates).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct WindowId(pub u64);

/// Monotonic GPU device/surface generation counter used for `< 100 ms`
/// Direct3D/Direct2D device-loss recovery (`TECHNICAL_DESIGN.md` Section 4.4).
#[derive(
    Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize,
)]
#[serde(transparent)]
pub struct GenerationId(pub u64);

impl GenerationId {
    /// Initial GPU generation (`0`).
    pub const INITIAL: Self = Self(0);

    /// Advances to the next generation after a device reset.
    #[must_use]
    pub const fn next(self) -> Self {
        Self(self.0.wrapping_add(1))
    }

    /// Returns the raw generation counter value.
    #[must_use]
    pub const fn raw(self) -> u64 {
        self.0
    }
}

/// Canonical lowercase hyphenated Windows Virtual Desktop GUID
/// (`xxxxxxxx-xxxx-xxxx-xxxx-xxxxxxxxxxxx`), stored as 16 raw bytes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct VirtualDesktopGuid([u8; 16]);

impl VirtualDesktopGuid {
    /// Constructs a GUID from 16 raw bytes (big-endian RFC-4122 display order).
    #[must_use]
    pub const fn from_bytes(bytes: [u8; 16]) -> Self {
        Self(bytes)
    }

    /// Returns the 16 underlying bytes.
    #[must_use]
    pub const fn as_bytes(&self) -> &[u8; 16] {
        &self.0
    }

    /// Parses a GUID string with or without surrounding `{...}` braces.
    pub fn parse(raw: &str) -> CoreResult<Self> {
        let trimmed = raw.trim();
        let inner = trimmed
            .strip_prefix('{')
            .and_then(|s| s.strip_suffix('}'))
            .unwrap_or(trimmed);

        let parts: Vec<&str> = inner.split('-').collect();
        let expected_lens = [8usize, 4, 4, 4, 12];
        if parts.len() != expected_lens.len()
            || parts
                .iter()
                .zip(expected_lens)
                .any(|(part, len)| part.len() != len)
        {
            return Err(CoreError::InvalidParameter {
                name: "virtual_desktop_guid",
                reason: format!("expected canonical 8-4-4-4-12 GUID, got `{raw}`"),
            });
        }

        let mut bytes = [0u8; 16];
        let mut out_idx = 0usize;
        for part in parts {
            let raw_bytes = part.as_bytes();
            let mut i = 0usize;
            while i < raw_bytes.len() {
                let hi = hex_nibble(raw_bytes[i]).ok_or_else(|| CoreError::InvalidParameter {
                    name: "virtual_desktop_guid",
                    reason: format!("invalid hex digit in GUID `{raw}`"),
                })?;
                let lo =
                    hex_nibble(raw_bytes[i + 1]).ok_or_else(|| CoreError::InvalidParameter {
                        name: "virtual_desktop_guid",
                        reason: format!("invalid hex digit in GUID `{raw}`"),
                    })?;
                bytes[out_idx] = (hi << 4) | lo;
                out_idx += 1;
                i += 2;
            }
        }
        Ok(Self(bytes))
    }
}

impl fmt::Display for VirtualDesktopGuid {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let b = &self.0;
        write!(
            f,
            "{:02x}{:02x}{:02x}{:02x}-{:02x}{:02x}-{:02x}{:02x}-{:02x}{:02x}-{:02x}{:02x}{:02x}{:02x}{:02x}{:02x}",
            b[0],
            b[1],
            b[2],
            b[3],
            b[4],
            b[5],
            b[6],
            b[7],
            b[8],
            b[9],
            b[10],
            b[11],
            b[12],
            b[13],
            b[14],
            b[15]
        )
    }
}

impl Serialize for VirtualDesktopGuid {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: serde::Serializer,
    {
        serializer.serialize_str(&self.to_string())
    }
}

impl<'de> Deserialize<'de> for VirtualDesktopGuid {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: serde::Deserializer<'de>,
    {
        let s = String::deserialize(deserializer)?;
        Self::parse(&s).map_err(serde::de::Error::custom)
    }
}

/// Per-Virtual-Desktop visibility scope for Desktop Zones and Widgets.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "mode", content = "desktops", rename_all = "snake_case")]
pub enum VirtualDesktopScope {
    /// Visible across all Windows 11 Virtual Desktops (default).
    #[default]
    All,
    /// Visible strictly on the specified Virtual Desktop GUIDs.
    Pinned(Vec<VirtualDesktopGuid>),
}

impl VirtualDesktopScope {
    /// Evaluates whether an overlay with this scope should be visible on
    /// `active_desktop`.
    #[must_use]
    pub fn is_visible_on(&self, active_desktop: Option<VirtualDesktopGuid>) -> bool {
        match self {
            Self::All => true,
            Self::Pinned(list) => match active_desktop {
                Some(current) => list.contains(&current),
                // Fail-open when Windows does not report an active desktop ID
                // (e.g., transient shell restart), avoiding permanently hidden Zones.
                None => true,
            },
        }
    }
}

/// Win32 file attributes relevant to Desktop Zones and OneDrive Files On-Demand
/// anti-hydration policy (`AGENTS.md` Section 4.9).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct FileAttributes {
    /// `FILE_ATTRIBUTE_READONLY` (`0x0000_0001`).
    pub read_only: bool,
    /// `FILE_ATTRIBUTE_HIDDEN` (`0x0000_0002`).
    pub hidden: bool,
    /// `FILE_ATTRIBUTE_SYSTEM` (`0x0000_0004`).
    pub system: bool,
    /// `FILE_ATTRIBUTE_DIRECTORY` (`0x0000_0010`).
    pub directory: bool,
    /// `FILE_ATTRIBUTE_OFFLINE` (`0x0000_1000`).
    pub offline: bool,
    /// `FILE_ATTRIBUTE_RECALL_ON_OPEN` (`0x0004_0000`).
    pub recall_on_open: bool,
    /// `FILE_ATTRIBUTE_RECALL_ON_DATA_ACCESS` (`0x0040_0000`).
    pub recall_on_data_access: bool,
}

impl FileAttributes {
    /// Win32 `FILE_ATTRIBUTE_READONLY`.
    pub const WIN32_READONLY: u32 = 0x0000_0001;
    /// Win32 `FILE_ATTRIBUTE_HIDDEN`.
    pub const WIN32_HIDDEN: u32 = 0x0000_0002;
    /// Win32 `FILE_ATTRIBUTE_SYSTEM`.
    pub const WIN32_SYSTEM: u32 = 0x0000_0004;
    /// Win32 `FILE_ATTRIBUTE_DIRECTORY`.
    pub const WIN32_DIRECTORY: u32 = 0x0000_0010;
    /// Win32 `FILE_ATTRIBUTE_OFFLINE`.
    pub const WIN32_OFFLINE: u32 = 0x0000_1000;
    /// Win32 `FILE_ATTRIBUTE_RECALL_ON_OPEN`.
    pub const WIN32_RECALL_ON_OPEN: u32 = 0x0004_0000;
    /// Win32 `FILE_ATTRIBUTE_RECALL_ON_DATA_ACCESS`.
    pub const WIN32_RECALL_ON_DATA_ACCESS: u32 = 0x0040_0000;

    /// Decodes a raw Win32 `dwFileAttributes` bitmask.
    #[must_use]
    pub const fn from_win32_bits(bits: u32) -> Self {
        Self {
            read_only: (bits & Self::WIN32_READONLY) != 0,
            hidden: (bits & Self::WIN32_HIDDEN) != 0,
            system: (bits & Self::WIN32_SYSTEM) != 0,
            directory: (bits & Self::WIN32_DIRECTORY) != 0,
            offline: (bits & Self::WIN32_OFFLINE) != 0,
            recall_on_open: (bits & Self::WIN32_RECALL_ON_OPEN) != 0,
            recall_on_data_access: (bits & Self::WIN32_RECALL_ON_DATA_ACCESS) != 0,
        }
    }

    /// Returns `true` if opening file contents or requesting non-cached
    /// thumbnails would trigger OneDrive / Cloud Files hydration.
    #[must_use]
    pub const fn is_cloud_only(self) -> bool {
        self.offline || self.recall_on_open || self.recall_on_data_access
    }
}

/// Modifier keys for a global `RegisterHotKey` chord.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct HotkeyModifiers {
    /// Windows logo key (`MOD_WIN`).
    pub win: bool,
    /// Alt key (`MOD_ALT`).
    pub alt: bool,
    /// Control key (`MOD_CONTROL`).
    pub ctrl: bool,
    /// Shift key (`MOD_SHIFT`).
    pub shift: bool,
}

impl HotkeyModifiers {
    /// Returns `true` if at least one modifier key is enabled.
    #[must_use]
    pub const fn any(self) -> bool {
        self.win || self.alt || self.ctrl || self.shift
    }
}

/// Parsed global hotkey chord (e.g., `"Win+Alt+D"`, `"Win+Alt+Comma"`).
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct HotkeyBinding {
    /// Active modifier keys.
    pub modifiers: HotkeyModifiers,
    /// Normalized primary key name (e.g., `"D"`, `"Z"`, `"Comma"`).
    pub key: String,
}

impl HotkeyBinding {
    /// Parses a chord string such as `"Win+Alt+D"` or `"Ctrl+Shift+F1"`.
    pub fn parse(chord: &str) -> CoreResult<Self> {
        let mut modifiers = HotkeyModifiers::default();
        let mut key: Option<String> = None;

        for token in chord.split('+').map(str::trim).filter(|t| !t.is_empty()) {
            match token.to_ascii_lowercase().as_str() {
                "win" | "super" | "meta" => modifiers.win = true,
                "alt" => modifiers.alt = true,
                "ctrl" | "control" => modifiers.ctrl = true,
                "shift" => modifiers.shift = true,
                _ => {
                    if key.is_some() {
                        return Err(CoreError::InvalidParameter {
                            name: "hotkey",
                            reason: format!("multiple primary keys in chord `{chord}`"),
                        });
                    }
                    key = Some(normalize_key_token(token));
                }
            }
        }

        let Some(primary_key) = key else {
            return Err(CoreError::InvalidParameter {
                name: "hotkey",
                reason: format!("missing primary key in chord `{chord}`"),
            });
        };

        if !modifiers.any() {
            return Err(CoreError::InvalidParameter {
                name: "hotkey",
                reason: format!("global hotkey `{chord}` requires at least one modifier"),
            });
        }

        Ok(Self {
            modifiers,
            key: primary_key,
        })
    }
}

impl fmt::Display for HotkeyBinding {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let mut parts: Vec<&str> = Vec::with_capacity(5);
        if self.modifiers.win {
            parts.push("Win");
        }
        if self.modifiers.ctrl {
            parts.push("Ctrl");
        }
        if self.modifiers.alt {
            parts.push("Alt");
        }
        if self.modifiers.shift {
            parts.push("Shift");
        }
        parts.push(&self.key);
        f.write_str(&parts.join("+"))
    }
}

fn normalize_key_token(token: &str) -> String {
    if token.eq_ignore_ascii_case("comma") || token == "," {
        "Comma".to_owned()
    } else if token.eq_ignore_ascii_case("period") || token == "." {
        "Period".to_owned()
    } else if token.len() == 1 {
        token.to_ascii_uppercase()
    } else {
        let mut chars = token.chars();
        match chars.next() {
            Some(first) => {
                let mut normalized = first.to_ascii_uppercase().to_string();
                normalized.push_str(&chars.as_str().to_ascii_lowercase());
                normalized
            }
            None => String::new(),
        }
    }
}

const fn hex_nibble(byte: u8) -> Option<u8> {
    match byte {
        b'0'..=b'9' => Some(byte - b'0'),
        b'a'..=b'f' => Some(byte - b'a' + 10),
        b'A'..=b'F' => Some(byte - b'A' + 10),
        _ => None,
    }
}
