//! Layer 3 (global `theme.toml`) and Layer 4 (per-module / per-Dock) mix-and-match
//! override models (`TECHNICAL_DESIGN.md` Section 4.1, `PRD.md` `FR-FLAVOURS-02`).

use ijad_core::{AccentSource, ColorMode, FlavourId};
use serde::{Deserialize, Serialize};

use crate::model::manifest::{IconSetKind, IndicatorStyle, TooltipStyle};

/// Sparse user/module override set applied at Layer 3 (`theme.toml`) or Layer 4
/// (per-Dock / per-Zone / per-Widget overrides).
///
/// Every field is `Option<T>`: `None` inherits the value from the lower cascade
/// layer, while `Some(v)` overrides it (subject to safe numeric clamping and
/// mandatory Layer 2 OS accessibility guards).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct ThemeOverrides {
    /// Optional per-module base flavour override (e.g., Monitor 2 Dock using `fluent`
    /// while Monitor 1 Dock uses `glass`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub flavour_id: Option<FlavourId>,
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
    /// Override internal UI chrome icon pack (`fluent_system` or `lucide`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub icon_set: Option<IconSetKind>,
    /// Override SVG icon stroke width (`0.5..=4.0`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub icon_stroke_width: Option<f32>,
    /// Override Dock running indicator style.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub indicator_style: Option<IndicatorStyle>,
    /// Override tooltip presentation style.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tooltip_style: Option<TooltipStyle>,
    /// Override whether Dock magnification wave is enabled.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub magnification_enabled: Option<bool>,
    /// Override peak Dock magnification scale (`1.0..=2.5`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub magnification_scale: Option<f32>,
    /// Whether Windows Battery / Energy Saver triggers automatic Eco Downgrade
    /// (disabling live backdrop blur). Defaults to `true`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub eco_on_battery_saver: Option<bool>,
}

impl ThemeOverrides {
    /// Returns `true` when no override fields are set.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        *self == Self::default()
    }
}
