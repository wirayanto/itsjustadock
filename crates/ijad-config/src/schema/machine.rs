//! Machine-local EDID topology layout schema (`machines/<machine_id>.toml`,
//! `TECHNICAL_DESIGN.md` Section 7.1 & 7.2).
//!
//! Hardware monitor bindings (`monitor_target`), DIP coordinates, screen edges,
//! Dock layering, Zone roll-up state, and Windows 11 Virtual Desktop GUID pins
//! live strictly per machine so syncing portable config across PCs never
//! clobbers another machine's monitor placements.

use std::collections::BTreeMap;
use std::path::PathBuf;

use ijad_core::{
    DockId, DockLayerMode, MonitorTarget, RectDip, ScreenEdge, TopologyFingerprint,
    VirtualDesktopScope, WidgetId, ZoneId,
};
use serde::{Deserialize, Deserializer, Serialize, Serializer};

use crate::error::{ConfigError, ConfigResult};
use crate::schema::common::CONFIG_SCHEMA_VERSION;

/// Machine-local placement of a logical Dock within a specific monitor topology.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DockPlacement {
    /// Physical monitor binding (`"primary"`, `"follow_cursor"`, or `"edid:<device_path>"`).
    #[serde(default, with = "monitor_target_serde")]
    pub monitor_target: MonitorTarget,
    /// Screen edge anchor (`top`, `bottom`, `left`, `right`).
    #[serde(default = "default_bottom_edge")]
    pub edge: ScreenEdge,
    /// Layering / auto-hide policy (`floating`, `intellihide`, `appbar`, `desktop`).
    #[serde(default, with = "dock_layer_serde")]
    pub layer: DockLayerMode,
    /// Optional per-placement Breeze Auto De-Float mix-and-match override.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub auto_defloat: Option<bool>,
    /// Optional Edge Trigger hover dwell delay in milliseconds.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hover_dwell_ms: Option<u32>,
    /// Optional floating offset override from the anchored screen edge in DIPs.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub offset_dip: Option<f32>,
}

impl Default for DockPlacement {
    fn default() -> Self {
        Self {
            monitor_target: MonitorTarget::Primary,
            edge: ScreenEdge::Bottom,
            layer: DockLayerMode::Intellihide,
            auto_defloat: None,
            hover_dwell_ms: None,
            offset_dip: None,
        }
    }
}

/// Machine-local placement of a Desktop Zone or Folder Portal within a topology.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ZonePlacement {
    /// Physical monitor binding (`"primary"` or `"edid:<device_path>"`).
    #[serde(default, with = "monitor_target_serde")]
    pub monitor_target: MonitorTarget,
    /// Position & size relative to the target monitor's work-area in DIPs.
    #[serde(default = "default_zone_bounds")]
    pub bounds_dip: RectDip,
    /// Whether the Zone is currently folded via Roll-Up (`~32 DIP`).
    #[serde(default)]
    pub rolled_up: bool,
    /// Temporarily unroll on cursor hover while `rolled_up` is `true`.
    #[serde(default = "default_true")]
    pub hover_unroll: bool,
    /// Per-Virtual-Desktop pinning scope (`All` or `Pinned([GUID, ...])`).
    #[serde(default)]
    pub virtual_desktops: VirtualDesktopScope,
}

impl Default for ZonePlacement {
    fn default() -> Self {
        Self {
            monitor_target: MonitorTarget::Primary,
            bounds_dip: default_zone_bounds(),
            rolled_up: false,
            hover_unroll: true,
            virtual_desktops: VirtualDesktopScope::All,
        }
    }
}

/// Machine-local placement of a Widget instance within a topology.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct WidgetPlacement {
    /// Physical monitor binding (`"primary"` or `"edid:<device_path>"`).
    #[serde(default, with = "monitor_target_serde")]
    pub monitor_target: MonitorTarget,
    /// Position & size relative to the target monitor's work-area in DIPs.
    #[serde(default = "default_widget_bounds")]
    pub bounds_dip: RectDip,
    /// Per-Virtual-Desktop pinning scope (`All` or `Pinned([GUID, ...])`).
    #[serde(default)]
    pub virtual_desktops: VirtualDesktopScope,
}

impl Default for WidgetPlacement {
    fn default() -> Self {
        Self {
            monitor_target: MonitorTarget::Primary,
            bounds_dip: default_widget_bounds(),
            virtual_desktops: VirtualDesktopScope::All,
        }
    }
}

/// Placement tables for a single EDID monitor topology fingerprint
/// (`[topologies."<fingerprint>"]`).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct TopologyLayout {
    /// Dock placements keyed by logical [`DockId`].
    #[serde(default)]
    pub docks: BTreeMap<DockId, DockPlacement>,
    /// Zone placements keyed by logical [`ZoneId`].
    #[serde(default)]
    pub zones: BTreeMap<ZoneId, ZonePlacement>,
    /// Widget placements keyed by logical [`WidgetId`].
    #[serde(default)]
    pub widgets: BTreeMap<WidgetId, WidgetPlacement>,
}

/// Machine-local layout profile (`<sync_root>/machines/<machine_id>.toml`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MachineLayoutConfig {
    /// Configuration schema version (`1`).
    #[serde(default = "default_schema_version")]
    pub schema_version: u32,
    /// Per-topology monitor placements keyed by [`TopologyFingerprint`].
    #[serde(default)]
    pub topologies: BTreeMap<TopologyFingerprint, TopologyLayout>,
}

impl Default for MachineLayoutConfig {
    fn default() -> Self {
        Self {
            schema_version: CONFIG_SCHEMA_VERSION,
            topologies: BTreeMap::new(),
        }
    }
}

impl MachineLayoutConfig {
    /// Validates `schema_version` and placement bounds sanity.
    pub fn validate(&self, path_hint: &str) -> ConfigResult<()> {
        if self.schema_version != CONFIG_SCHEMA_VERSION {
            return Err(ConfigError::UnsupportedSchemaVersion {
                path: PathBuf::from(path_hint),
                found: self.schema_version,
                max_supported: CONFIG_SCHEMA_VERSION,
            });
        }
        for (topo, layout) in &self.topologies {
            if topo.as_str().trim().is_empty() {
                return Err(ConfigError::Validation {
                    field: "topologies",
                    reason: "topology fingerprint key must not be empty".to_owned(),
                });
            }
            for (dock_id, placement) in &layout.docks {
                if let Some(offset) = placement.offset_dip
                    && (!offset.is_finite() || offset < 0.0)
                {
                    return Err(ConfigError::Validation {
                        field: "topologies.docks.offset_dip",
                        reason: format!("dock `{}` has invalid offset_dip `{offset}`", dock_id.0),
                    });
                }
            }
        }
        Ok(())
    }
}

mod monitor_target_serde {
    use super::*;

    pub fn serialize<S>(target: &MonitorTarget, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        serializer.serialize_str(&target.to_config_string())
    }

    pub fn deserialize<'de, D>(deserializer: D) -> Result<MonitorTarget, D::Error>
    where
        D: Deserializer<'de>,
    {
        let raw = String::deserialize(deserializer)?;
        MonitorTarget::parse(&raw).map_err(serde::de::Error::custom)
    }
}

mod dock_layer_serde {
    use super::*;

    pub fn serialize<S>(layer: &DockLayerMode, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        let s = match layer {
            DockLayerMode::Floating => "floating",
            DockLayerMode::Intellihide => "intellihide",
            DockLayerMode::AppBar => "appbar",
            DockLayerMode::DesktopOnly => "desktop",
        };
        serializer.serialize_str(s)
    }

    pub fn deserialize<'de, D>(deserializer: D) -> Result<DockLayerMode, D::Error>
    where
        D: Deserializer<'de>,
    {
        let raw = String::deserialize(deserializer)?;
        match raw.trim().to_ascii_lowercase().as_str() {
            "floating" => Ok(DockLayerMode::Floating),
            "intellihide" => Ok(DockLayerMode::Intellihide),
            "appbar" | "app_bar" => Ok(DockLayerMode::AppBar),
            "desktop" | "desktop_only" => Ok(DockLayerMode::DesktopOnly),
            other => Err(serde::de::Error::custom(format!(
                "invalid dock layer `{other}` (expected floating, intellihide, appbar, or desktop)"
            ))),
        }
    }
}

const fn default_schema_version() -> u32 {
    CONFIG_SCHEMA_VERSION
}

const fn default_bottom_edge() -> ScreenEdge {
    ScreenEdge::Bottom
}

const fn default_true() -> bool {
    true
}

fn default_zone_bounds() -> RectDip {
    RectDip::new(32.0, 32.0, 320.0, 260.0)
}

fn default_widget_bounds() -> RectDip {
    RectDip::new(32.0, 32.0, 260.0, 140.0)
}
