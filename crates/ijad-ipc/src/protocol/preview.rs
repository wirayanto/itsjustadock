//! `kind = "preview_patch"` ephemeral 60 Hz live-preview payloads streamed from
//! the isolated Settings UI to the Core Runner (`docs/TECHNICAL_DESIGN.md` §8).
//!
//! Preview patches are applied strictly in-memory without writing TOML files,
//! and are automatically reverted by the Core Runner if the Settings UI pipe
//! disconnects before committing changes.

use ijad_core::{
    AccentSource, ColorMode, DockId, DockLayerMode, FlavourId, ModuleKind, MonitorTarget, RectDip,
    ScreenEdge, VirtualDesktopScope, WidgetId, ZoneId,
};
use serde::{Deserialize, Serialize};

use crate::error::{IpcError, IpcResult};

/// Ephemeral in-memory preview patch streamed from Settings UI at up to 60 Hz.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "target", rename_all = "snake_case")]
pub enum PreviewPatch {
    /// Live Flavour & mix-and-match token preview (global or scoped to a module/Dock).
    Flavour {
        /// Optional temporary base flavour switch (`fluent`, `glass`, `adwaita`, `breeze`, or custom ID).
        #[serde(default, skip_serializing_if = "Option::is_none")]
        active_flavour: Option<FlavourId>,
        /// Optional module scope (`None` previews globally across all active modules).
        #[serde(default, skip_serializing_if = "Option::is_none")]
        scope: Option<ModuleKind>,
        /// Optional per-Dock scope when previewing a single Dock override.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        dock_id: Option<DockId>,
        /// Sparse Layer 3 / Layer 4 theme token overrides.
        #[serde(default)]
        overrides: FlavourPreviewOverrides,
    },

    /// Live geometry, placement, or behavior preview for a single Dock instance.
    DockLayout {
        /// Target Dock identifier.
        dock_id: DockId,
        /// Optional monitor binding target preview.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        monitor_target: Option<MonitorTarget>,
        /// Optional screen edge preview.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        edge: Option<ScreenEdge>,
        /// Optional layering / auto-hide strategy preview.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        layer: Option<DockLayerMode>,
        /// Optional base icon size in DIPs.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        icon_size_dip: Option<f32>,
        /// Optional floating edge gap in DIPs.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        floating_gap_dip: Option<f32>,
        /// Optional peak magnification scale factor.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        magnification_scale: Option<f32>,
        /// Optional Breeze-style Auto De-Float toggle.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        auto_defloat: Option<bool>,
    },

    /// Live geometry, opacity, or Virtual Desktop scope preview for a Desktop Zone.
    ZoneLayout {
        /// Target Zone identifier.
        zone_id: ZoneId,
        /// Optional Zone rectangle in DIPs.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        bounds_dip: Option<RectDip>,
        /// Optional surface opacity (`0.0..=1.0`).
        #[serde(default, skip_serializing_if = "Option::is_none")]
        opacity: Option<f32>,
        /// Optional Roll-Up folded state preview.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        rolled_up: Option<bool>,
        /// Optional Per-Virtual-Desktop visibility scope preview.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        virtual_desktops: Option<VirtualDesktopScope>,
    },

    /// Live geometry, opacity, or lock state preview for a Desktop Widget.
    WidgetLayout {
        /// Target Widget identifier.
        widget_id: WidgetId,
        /// Optional Widget rectangle in DIPs.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        bounds_dip: Option<RectDip>,
        /// Optional surface opacity (`0.0..=1.0`).
        #[serde(default, skip_serializing_if = "Option::is_none")]
        opacity: Option<f32>,
        /// Optional click-through lock preview (`WS_EX_TRANSPARENT`).
        #[serde(default, skip_serializing_if = "Option::is_none")]
        click_through: Option<bool>,
        /// Optional Per-Virtual-Desktop visibility scope preview.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        virtual_desktops: Option<VirtualDesktopScope>,
    },
}

/// Wire-compatible mirror of sparse Layer 3 / Layer 4 Flavour mix-and-match
/// overrides (`ijad_flavour::ThemeOverrides`) kept decoupled from `ijad-flavour`
/// to preserve Clean Architecture layer boundaries.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct FlavourPreviewOverrides {
    /// Override Dark/Light/Auto preference.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub color_mode: Option<ColorMode>,
    /// Override accent source policy (`FollowWindows`, `FlavourNative`, `Custom`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub accent_source: Option<AccentSource>,
    /// Override Gaussian backdrop blur radius in DIPs (`0.0..=48.0`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub blur_radius: Option<f32>,
    /// Override backdrop saturation multiplier (`0.0..=2.5`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub saturation: Option<f32>,
    /// Override Acrylic luminosity blend stage.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub luminosity_blend: Option<bool>,
    /// Override diagonal Direct2D specular rim highlight.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub specular_rim: Option<bool>,
    /// Override tiled Acrylic noise grain opacity (`0.0..=0.25`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub noise_opacity: Option<f32>,
    /// Override Breeze-style Auto De-Float on maximized window contact.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub auto_defloat: Option<bool>,
    /// Override G2 Squircle corner smoothing (`0.0..=1.0`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub corner_smoothing: Option<f32>,
    /// Override small corner radius in DIPs (`0.0..=48.0`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub corner_radius_sm: Option<f32>,
    /// Override medium corner radius in DIPs (`0.0..=48.0`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub corner_radius_md: Option<f32>,
    /// Override large corner radius in DIPs (`0.0..=48.0`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub corner_radius_lg: Option<f32>,
    /// Override Dock floating gap in DIPs (`0.0..=32.0`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub dock_floating_gap: Option<f32>,
    /// Override primary UI font family.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ui_font: Option<String>,
    /// Override monospace tabular font family.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mono_font: Option<String>,
    /// Override base body font size in DIPs (`8.0..=48.0`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub base_font_size: Option<f32>,
    /// Override internal UI chrome icon pack (`"fluent_system"` or `"lucide"`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub icon_set: Option<String>,
    /// Override SVG icon stroke width (`0.5..=4.0`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub icon_stroke_width: Option<f32>,
    /// Override Dock running indicator style (e.g. `"pill"`, `"dot"`, `"underline"`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub indicator_style: Option<String>,
    /// Override tooltip presentation style.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tooltip_style: Option<String>,
    /// Override whether Dock magnification wave is enabled.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub magnification_enabled: Option<bool>,
    /// Override peak Dock magnification scale (`1.0..=2.5`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub magnification_scale: Option<f32>,
    /// Override Battery / Energy Saver Eco Downgrade flag.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub eco_on_battery_saver: Option<bool>,
}

impl FlavourPreviewOverrides {
    /// Returns `true` when no override field is populated.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        *self == Self::default()
    }

    /// Validates that all populated numeric fields are finite and string fields
    /// contain no interior NUL bytes.
    pub fn validate(&self) -> IpcResult<()> {
        validate_opt_finite("payload.overrides.blur_radius", self.blur_radius)?;
        validate_opt_finite("payload.overrides.saturation", self.saturation)?;
        validate_opt_finite("payload.overrides.noise_opacity", self.noise_opacity)?;
        validate_opt_finite("payload.overrides.corner_smoothing", self.corner_smoothing)?;
        validate_opt_finite("payload.overrides.corner_radius_sm", self.corner_radius_sm)?;
        validate_opt_finite("payload.overrides.corner_radius_md", self.corner_radius_md)?;
        validate_opt_finite("payload.overrides.corner_radius_lg", self.corner_radius_lg)?;
        validate_opt_finite(
            "payload.overrides.dock_floating_gap",
            self.dock_floating_gap,
        )?;
        validate_opt_finite("payload.overrides.base_font_size", self.base_font_size)?;
        validate_opt_finite(
            "payload.overrides.icon_stroke_width",
            self.icon_stroke_width,
        )?;
        validate_opt_finite(
            "payload.overrides.magnification_scale",
            self.magnification_scale,
        )?;

        validate_opt_text("payload.overrides.ui_font", self.ui_font.as_deref())?;
        validate_opt_text("payload.overrides.mono_font", self.mono_font.as_deref())?;
        validate_opt_text("payload.overrides.icon_set", self.icon_set.as_deref())?;
        validate_opt_text(
            "payload.overrides.indicator_style",
            self.indicator_style.as_deref(),
        )?;
        validate_opt_text(
            "payload.overrides.tooltip_style",
            self.tooltip_style.as_deref(),
        )?;

        Ok(())
    }
}

impl PreviewPatch {
    /// Validates identifiers, flavour slugs, and numeric finiteness on the preview patch.
    pub fn validate(&self) -> IpcResult<()> {
        match self {
            Self::Flavour {
                active_flavour,
                dock_id,
                overrides,
                ..
            } => {
                if let Some(flavour) = active_flavour {
                    FlavourId::new(flavour.as_str()).map_err(|err| IpcError::Validation {
                        field: "payload.active_flavour",
                        reason: err.to_string(),
                    })?;
                }
                if let Some(id) = dock_id {
                    validate_id("payload.dock_id", &id.0)?;
                }
                overrides.validate()
            }
            Self::DockLayout {
                dock_id,
                icon_size_dip,
                floating_gap_dip,
                magnification_scale,
                ..
            } => {
                validate_id("payload.dock_id", &dock_id.0)?;
                validate_opt_finite("payload.icon_size_dip", *icon_size_dip)?;
                validate_opt_finite("payload.floating_gap_dip", *floating_gap_dip)?;
                validate_opt_finite("payload.magnification_scale", *magnification_scale)
            }
            Self::ZoneLayout {
                zone_id,
                bounds_dip,
                opacity,
                ..
            } => {
                validate_id("payload.zone_id", &zone_id.0)?;
                validate_opt_rect("payload.bounds_dip", *bounds_dip)?;
                validate_opt_unit_interval("payload.opacity", *opacity)
            }
            Self::WidgetLayout {
                widget_id,
                bounds_dip,
                opacity,
                ..
            } => {
                validate_id("payload.widget_id", &widget_id.0)?;
                validate_opt_rect("payload.bounds_dip", *bounds_dip)?;
                validate_opt_unit_interval("payload.opacity", *opacity)
            }
        }
    }
}

fn validate_id(field: &'static str, value: &str) -> IpcResult<()> {
    if value.trim().is_empty() || value.contains('\0') {
        return Err(IpcError::Validation {
            field,
            reason: "identifier must be non-empty and contain no NUL bytes".to_owned(),
        });
    }
    Ok(())
}

fn validate_opt_text(field: &'static str, value: Option<&str>) -> IpcResult<()> {
    if let Some(s) = value
        && (s.trim().is_empty() || s.contains('\0'))
    {
        return Err(IpcError::Validation {
            field,
            reason: "string override must be non-empty and contain no NUL bytes".to_owned(),
        });
    }
    Ok(())
}

fn validate_opt_finite(field: &'static str, value: Option<f32>) -> IpcResult<()> {
    if let Some(v) = value
        && !v.is_finite()
    {
        return Err(IpcError::Validation {
            field,
            reason: "floating-point value must be finite".to_owned(),
        });
    }
    Ok(())
}

fn validate_opt_unit_interval(field: &'static str, value: Option<f32>) -> IpcResult<()> {
    if let Some(v) = value
        && (!v.is_finite() || !(0.0..=1.0).contains(&v))
    {
        return Err(IpcError::Validation {
            field,
            reason: format!("opacity `{v}` must be finite and within 0.0..=1.0"),
        });
    }
    Ok(())
}

fn validate_opt_rect(field: &'static str, rect: Option<RectDip>) -> IpcResult<()> {
    if let Some(r) = rect
        && (!r.x.is_finite()
            || !r.y.is_finite()
            || !r.width.is_finite()
            || !r.height.is_finite()
            || r.width < 0.0
            || r.height < 0.0)
    {
        return Err(IpcError::Validation {
            field,
            reason: "rectangle coordinates must be finite with non-negative dimensions".to_owned(),
        });
    }
    Ok(())
}
