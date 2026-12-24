//! Physical monitor identity (EDID hardware keys) and deterministic BLAKE3
//! topology fingerprinting (`TECHNICAL_DESIGN.md` Section 5.3).
//!
//! Layouts are keyed by `QueryDisplayConfig`'s stable `monitorDevicePath`
//! rather than volatile GDI names (`\\.\DISPLAY1`), preventing monitor
//! shuffling across docking/undocking and sleep/wake cycles.

use std::fmt;

use serde::{Deserialize, Serialize};

use crate::domain::error::{CoreError, CoreResult};
use crate::domain::geometry::{DpiScale, RectDip, RectPx, ScreenEdge};

const TOPOLOGY_DOMAIN_SEPARATOR: &[u8] = b"ijad:topology:v1:";

/// Normalized hardware monitor identifier derived from Win32
/// `DISPLAYCONFIG_TARGET_DEVICE_NAME.monitorDevicePath`.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct MonitorKey(String);

impl MonitorKey {
    /// Creates a normalized `MonitorKey` (trimmed and ASCII-uppercased for
    /// Windows device interface path case-insensitivity).
    pub fn new(device_path: impl AsRef<str>) -> CoreResult<Self> {
        let trimmed = device_path.as_ref().trim();
        if trimmed.is_empty() {
            return Err(CoreError::InvalidParameter {
                name: "monitor_device_path",
                reason: "monitor device path must not be empty".to_owned(),
            });
        }
        Ok(Self(trimmed.to_ascii_uppercase()))
    }

    /// Returns the normalized device path string.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for MonitorKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

/// Binding target selecting which physical monitor displays a Dock instance
/// (`machines/<id>.toml`).
#[derive(Debug, Clone, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MonitorTarget {
    /// Bind specifically to a physical monitor's EDID device path (`"edid:..."`).
    Edid(MonitorKey),
    /// Bind dynamically to whichever monitor Windows designates as primary (`"primary"`).
    #[default]
    Primary,
    /// Follow the active cursor monitor dynamically (`"follow_cursor"`).
    FollowCursor,
}

impl MonitorTarget {
    /// Parses configuration syntax: `"primary"`, `"follow_cursor"`, or `"edid:<device_path>"`.
    pub fn parse(raw: &str) -> CoreResult<Self> {
        let trimmed = raw.trim();
        if trimmed.eq_ignore_ascii_case("primary") {
            Ok(Self::Primary)
        } else if trimmed.eq_ignore_ascii_case("follow_cursor") {
            Ok(Self::FollowCursor)
        } else if let Some(rest) = trimmed
            .strip_prefix("edid:")
            .or_else(|| trimmed.strip_prefix("EDID:"))
        {
            Ok(Self::Edid(MonitorKey::new(rest)?))
        } else {
            Err(CoreError::InvalidParameter {
                name: "monitor_target",
                reason: format!(
                    "expected `primary`, `follow_cursor`, or `edid:<path>`, got `{raw}`"
                ),
            })
        }
    }

    /// Formats as the canonical TOML string representation.
    #[must_use]
    pub fn to_config_string(&self) -> String {
        match self {
            Self::Primary => "primary".to_owned(),
            Self::FollowCursor => "follow_cursor".to_owned(),
            Self::Edid(key) => format!("edid:{key}"),
        }
    }
}

impl fmt::Display for MonitorTarget {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.to_config_string())
    }
}

/// Snapshot of an active physical monitor reported by `QueryDisplayConfig` +
/// `GetMonitorInfoW` + `GetDpiForMonitor`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MonitorInfo {
    /// Stable hardware EDID-backed device path.
    pub key: MonitorKey,
    /// Human-readable monitor model name for Settings UI (e.g., `"LG UltraFine 27"`).
    pub friendly_name: String,
    /// Whether Windows marks this monitor as the primary display.
    pub is_primary: bool,
    /// Full monitor bounds in physical virtual-screen pixels.
    pub bounds_px: RectPx,
    /// Work-area bounds excluding Windows Taskbar / AppBars, in physical pixels.
    pub work_area_px: RectPx,
    /// Effective `PerMonitorV2` DPI scale.
    pub dpi: DpiScale,
}

impl MonitorInfo {
    /// Monitor bounds converted to DIPs using this monitor's DPI scale.
    #[must_use]
    pub fn bounds_dip(&self) -> RectDip {
        self.dpi.rect_px_to_dip(self.bounds_px)
    }

    /// Monitor work area converted to DIPs using this monitor's DPI scale.
    #[must_use]
    pub fn work_area_dip(&self) -> RectDip {
        self.dpi.rect_px_to_dip(self.work_area_px)
    }

    /// Returns `true` if `edge` of `self` directly touches the opposing edge of
    /// `neighbor` along a shared span (used for Edge Trigger shared-border dwell
    /// protection so cross-monitor cursor movement does not misfire auto-hide).
    #[must_use]
    pub fn shares_edge_with(&self, neighbor: &Self, edge: ScreenEdge) -> bool {
        if self.key == neighbor.key {
            return false;
        }
        let a = self.bounds_px;
        let b = neighbor.bounds_px;
        let horizontal_overlap = a.left < b.right && a.right > b.left;
        let vertical_overlap = a.top < b.bottom && a.bottom > b.top;

        match edge {
            ScreenEdge::Left => a.left == b.right && vertical_overlap,
            ScreenEdge::Right => a.right == b.left && vertical_overlap,
            ScreenEdge::Top => a.top == b.bottom && horizontal_overlap,
            ScreenEdge::Bottom => a.bottom == b.top && horizontal_overlap,
        }
    }
}

/// Deterministic hardware topology key (`topo_<16-hex>`) identifying the exact
/// set of currently connected physical monitors, independent of enumeration
/// order or GDI `\\.\DISPLAYx` numbering.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct TopologyFingerprint(String);

impl TopologyFingerprint {
    /// Computes a deterministic BLAKE3 fingerprint from any iterator of
    /// [`MonitorKey`]s. Duplicate keys and differing ordering produce the
    /// exact same fingerprint.
    #[must_use]
    pub fn from_keys<'a>(keys: impl IntoIterator<Item = &'a MonitorKey>) -> Self {
        let mut sorted: Vec<&str> = keys.into_iter().map(MonitorKey::as_str).collect();
        sorted.sort_unstable();
        sorted.dedup();

        let mut hasher = blake3::Hasher::new();
        hasher.update(TOPOLOGY_DOMAIN_SEPARATOR);
        for key in sorted {
            hasher.update(key.as_bytes());
            hasher.update(&[0u8]);
        }
        let digest = hasher.finalize();
        let hex = digest.to_hex();
        let short = &hex.as_str()[..16];
        Self(format!("topo_{short}"))
    }

    /// Convenience helper computing the fingerprint directly from [`MonitorInfo`]s.
    #[must_use]
    pub fn from_monitors(monitors: &[MonitorInfo]) -> Self {
        Self::from_keys(monitors.iter().map(|m| &m.key))
    }

    /// Returns the fingerprint string (e.g., `"topo_a1b2c3d4e5f60718"`).
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for TopologyFingerprint {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

/// Resolves a [`MonitorTarget`] against currently attached monitors and an
/// optional physical cursor coordinate `(x, y)`.
///
/// For `FollowCursor`, falls back to the primary monitor (or first monitor) if
/// `cursor_px` is `None` or outside all monitor rectangles.
#[must_use]
pub fn resolve_monitor<'a>(
    target: &MonitorTarget,
    monitors: &'a [MonitorInfo],
    cursor_px: Option<(i32, i32)>,
) -> Option<&'a MonitorInfo> {
    if monitors.is_empty() {
        return None;
    }

    match target {
        MonitorTarget::Edid(key) => monitors.iter().find(|m| &m.key == key),
        MonitorTarget::Primary => monitors
            .iter()
            .find(|m| m.is_primary)
            .or_else(|| monitors.first()),
        MonitorTarget::FollowCursor => {
            if let Some((cx, cy)) = cursor_px
                && let Some(hit) = monitors.iter().find(|m| m.bounds_px.contains_point(cx, cy))
            {
                return Some(hit);
            }
            monitors
                .iter()
                .find(|m| m.is_primary)
                .or_else(|| monitors.first())
        }
    }
}
