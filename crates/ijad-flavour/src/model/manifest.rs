//! Declarative `flavour.toml` manifest schema and safe numeric clamping rules.
//!
//! Matches `TECHNICAL_DESIGN.md` Section 7.2 and `RESEARCH.md` Topics 101–118.
//! All numeric tokens are bounded by [`clamp_finite`] so malformed or hostile
//! `.ijadflavour` manifests can never inject `NaN`, `Inf`, negative radii, or
//! GPU-DoS blur radii into the compositor.

use ijad_core::{CubicBezier, FlavourId, Rgba8, SpringConfig};
use serde::{Deserialize, Serialize};

use crate::model::hex_color;

/// Supported `flavour.toml` schema version.
pub const FLAVOUR_SCHEMA_VERSION: u32 = 1;

/// Maximum safe Gaussian blur radius in DIPs (`TECHNICAL_DESIGN.md` Section 9).
pub const MAX_BLUR_RADIUS_DIP: f32 = 48.0;

/// Maximum safe corner radius in DIPs.
pub const MAX_CORNER_RADIUS_DIP: f32 = 48.0;

/// Maximum safe Dock floating edge gap in DIPs.
pub const MAX_FLOATING_GAP_DIP: f32 = 32.0;

/// Minimum allowed UI / mono font size in DIPs (`RESEARCH.md` Topic 118).
pub const MIN_FONT_SIZE_DIP: f32 = 8.0;

/// Maximum allowed UI / mono font size in DIPs (`RESEARCH.md` Topic 118).
pub const MAX_FONT_SIZE_DIP: f32 = 48.0;

/// Minimum safe backdrop saturation multiplier.
pub const MIN_SATURATION: f32 = 0.0;

/// Maximum safe backdrop saturation multiplier.
pub const MAX_SATURATION: f32 = 2.5;

/// Maximum safe acrylic noise grain opacity.
pub const MAX_NOISE_OPACITY: f32 = 0.25;

/// Minimum safe stroke width for Direct2D SVG chrome icons.
pub const MIN_ICON_STROKE_WIDTH: f32 = 0.5;

/// Maximum safe stroke width for Direct2D SVG chrome icons.
pub const MAX_ICON_STROKE_WIDTH: f32 = 4.0;

/// Minimum safe border width in DIPs.
pub const MIN_BORDER_WIDTH_DIP: f32 = 0.0;

/// Maximum safe border width in DIPs.
pub const MAX_BORDER_WIDTH_DIP: f32 = 4.0;

/// Minimum safe Dock magnification scale factor.
pub const MIN_MAGNIFICATION_SCALE: f32 = 1.0;

/// Maximum safe Dock magnification scale factor.
pub const MAX_MAGNIFICATION_SCALE: f32 = 2.5;

/// Clamps `value` into `[min, max]`, substituting `fallback` if `value` is `NaN` or infinite.
#[must_use]
pub fn clamp_finite(value: f32, min: f32, max: f32, fallback: f32) -> f32 {
    if value.is_finite() {
        value.clamp(min, max)
    } else {
        fallback.clamp(min, max)
    }
}

/// Internal UI chrome icon family rendered via Direct2D SVG (`ID2D1DeviceContext5`).
///
/// Strictly limited to MPL-2.0-compatible open-source icon sets (`MIT` / `ISC`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum IconSetKind {
    /// Microsoft Fluent UI System Icons (`MIT`).
    #[default]
    FluentSystem,
    /// Lucide Icons (`ISC`) with parameterized stroke width (`Glass`, `Adwaita`, `Breeze`).
    Lucide,
}

/// Primary motion curve primitive for a flavour (`RESEARCH.md` Topic 107).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MotionKind {
    /// Analytical damped spring physics (`Glass`, `Adwaita`).
    Spring,
    /// Parametric cubic-bezier easing (`Fluent`, `Breeze`).
    #[default]
    Bezier,
}

/// Running application indicator style rendered on Dock items (`RESEARCH.md` Topics 101–104).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum IndicatorStyle {
    /// Elongated accent pill (`16×3 DIP` active, `6×3 DIP` background) — `Fluent`.
    #[default]
    FluentPill,
    /// Subtle circular dot (`4×4 DIP`) — `Glass`, `Adwaita`.
    Dot,
    /// Crisp outer-edge accent bar (`2–3 DIP`) — `Breeze`.
    OuterEdgeBar,
}

/// Tooltip visual presentation style (`RESEARCH.md` Topics 101–104).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TooltipStyle {
    /// Standard rounded card tooltip (`Fluent`, `Adwaita`, `Breeze`).
    #[default]
    StandardCard,
    /// Floating pill tooltip with soft pointer beak (`Glass`).
    FloatingPillWithBeak,
}

/// Corner radii, smoothing, border thickness, and spacing tokens.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FlavourGeometry {
    /// Small control radius in DIPs (buttons, badges, small chips).
    pub corner_radius_sm: f32,
    /// Medium surface radius in DIPs (Zone cards, widgets, popups).
    pub corner_radius_md: f32,
    /// Large capsule radius in DIPs (Dock strip, large containers).
    pub corner_radius_lg: f32,
    /// Corner curvature smoothing in `0.0..=1.0` (`0.0` = RoundedRect, `0.6` = G2 Squircle).
    #[serde(default)]
    pub corner_smoothing: f32,
    /// Floating edge gap between Dock capsule and screen edge in DIPs.
    #[serde(default = "default_floating_gap")]
    pub dock_floating_gap: f32,
    /// Default stroke/outline thickness in DIPs (forced to `2.0` under High Contrast).
    #[serde(default = "default_border_width")]
    pub border_width: f32,
    /// Base Taffy spacing grid unit in DIPs (typically `4.0`).
    #[serde(default = "default_spacing_unit")]
    pub spacing_unit: f32,
}

impl FlavourGeometry {
    /// Returns a copy with all numeric values clamped to safe bounds.
    #[must_use]
    pub fn sanitized(&self) -> Self {
        Self {
            corner_radius_sm: clamp_finite(self.corner_radius_sm, 0.0, MAX_CORNER_RADIUS_DIP, 4.0),
            corner_radius_md: clamp_finite(self.corner_radius_md, 0.0, MAX_CORNER_RADIUS_DIP, 8.0),
            corner_radius_lg: clamp_finite(self.corner_radius_lg, 0.0, MAX_CORNER_RADIUS_DIP, 12.0),
            corner_smoothing: clamp_finite(self.corner_smoothing, 0.0, 1.0, 0.0),
            dock_floating_gap: clamp_finite(self.dock_floating_gap, 0.0, MAX_FLOATING_GAP_DIP, 8.0),
            border_width: clamp_finite(
                self.border_width,
                MIN_BORDER_WIDTH_DIP,
                MAX_BORDER_WIDTH_DIP,
                1.0,
            ),
            spacing_unit: clamp_finite(self.spacing_unit, 2.0, 16.0, 4.0),
        }
    }
}

/// Surface material and composition effect parameters.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FlavourMaterial {
    /// Gaussian blur radius in DIPs (`0.0` bypasses `HostBackdropBrush` completely).
    pub blur_radius: f32,
    /// Backdrop color saturation multiplier (`1.0` neutral, `1.35` for `Glass`).
    #[serde(default = "default_saturation")]
    pub saturation: f32,
    /// Enables Acrylic luminosity blend stage (`Fluent`).
    #[serde(default)]
    pub luminosity_blend: bool,
    /// Enables diagonal Direct2D specular rim highlight (`Glass`).
    #[serde(default)]
    pub specular_rim: bool,
    /// Opacity of tiled `128×128` noise texture (`0.02` for `Fluent`).
    #[serde(default)]
    pub noise_opacity: f32,
    /// Default Breeze-style Auto De-Float behavior when a maximized window touches the Dock.
    #[serde(default)]
    pub auto_defloat_default: bool,
}

impl FlavourMaterial {
    /// Returns a copy with all numeric values clamped to safe bounds.
    #[must_use]
    pub fn sanitized(&self) -> Self {
        Self {
            blur_radius: clamp_finite(self.blur_radius, 0.0, MAX_BLUR_RADIUS_DIP, 0.0),
            saturation: clamp_finite(self.saturation, MIN_SATURATION, MAX_SATURATION, 1.0),
            luminosity_blend: self.luminosity_blend,
            specular_rim: self.specular_rim,
            noise_opacity: clamp_finite(self.noise_opacity, 0.0, MAX_NOISE_OPACITY, 0.0),
            auto_defloat_default: self.auto_defloat_default,
        }
    }
}

/// Typography and internal UI iconography tokens.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FlavourTypography {
    /// Primary UI typeface (`"Segoe UI Variable"`, `"Inter Variable"`, `"Noto Sans Variable"`).
    pub ui_font: String,
    /// Monospace tabular-numeral typeface (`"JetBrains Mono Variable"`).
    #[serde(default = "default_mono_font")]
    pub mono_font: String,
    /// Body text font size in DIPs.
    #[serde(default = "default_base_font_size")]
    pub base_font_size: f32,
    /// Secondary/caption label font size in DIPs.
    #[serde(default = "default_caption_font_size")]
    pub caption_font_size: f32,
    /// Internal UI chrome icon family (`fluent_system` or `lucide`).
    #[serde(default)]
    pub icon_set: IconSetKind,
    /// Stroke width for stroke-based SVG icon packs (`Lucide`).
    #[serde(default = "default_icon_stroke_width")]
    pub icon_stroke_width: f32,
}

impl FlavourTypography {
    /// Returns a copy with empty font names defaulted and numeric sizes clamped.
    #[must_use]
    pub fn sanitized(&self) -> Self {
        let ui_font = if self.ui_font.trim().is_empty() {
            "Segoe UI Variable".to_owned()
        } else {
            self.ui_font.trim().to_owned()
        };
        let mono_font = if self.mono_font.trim().is_empty() {
            default_mono_font()
        } else {
            self.mono_font.trim().to_owned()
        };
        Self {
            ui_font,
            mono_font,
            base_font_size: clamp_finite(
                self.base_font_size,
                MIN_FONT_SIZE_DIP,
                MAX_FONT_SIZE_DIP,
                default_base_font_size(),
            ),
            caption_font_size: clamp_finite(
                self.caption_font_size,
                MIN_FONT_SIZE_DIP,
                MAX_FONT_SIZE_DIP,
                default_caption_font_size(),
            ),
            icon_set: self.icon_set,
            icon_stroke_width: clamp_finite(
                self.icon_stroke_width,
                MIN_ICON_STROKE_WIDTH,
                MAX_ICON_STROKE_WIDTH,
                default_icon_stroke_width(),
            ),
        }
    }
}

/// Motion curve, spring parameters, and Dock magnification defaults.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FlavourMotion {
    /// Preferred animation primitive (`spring` or `bezier`).
    #[serde(default)]
    pub kind: MotionKind,
    /// Primary spring stiffness `k`.
    #[serde(default = "default_stiffness")]
    pub stiffness: f32,
    /// Primary spring damping `c`.
    #[serde(default = "default_damping")]
    pub damping: f32,
    /// Launch bounce spring stiffness `k`.
    #[serde(default = "default_bounce_stiffness")]
    pub bounce_stiffness: f32,
    /// Launch bounce spring damping `c`.
    #[serde(default = "default_bounce_damping")]
    pub bounce_damping: f32,
    /// Cubic-bezier easing control points `[x1, y1, x2, y2]` for bezier transitions.
    #[serde(default = "default_bezier")]
    pub bezier: [f32; 4],
    /// Nominal transition duration in milliseconds.
    #[serde(default = "default_duration_ms")]
    pub duration_ms: u16,
    /// Whether parabolic Dock magnification is enabled by default for this flavour.
    #[serde(default)]
    pub magnification_default: bool,
    /// Peak Dock magnification scale factor (`1.0..=2.5`).
    #[serde(default = "default_magnification_scale")]
    pub magnification_scale: f32,
}

impl FlavourMotion {
    /// Returns a copy with all physics and animation parameters clamped safely.
    #[must_use]
    pub fn sanitized(&self) -> Self {
        Self {
            kind: self.kind,
            stiffness: clamp_finite(self.stiffness, 10.0, 2000.0, default_stiffness()),
            damping: clamp_finite(self.damping, 1.0, 200.0, default_damping()),
            bounce_stiffness: clamp_finite(
                self.bounce_stiffness,
                10.0,
                2000.0,
                default_bounce_stiffness(),
            ),
            bounce_damping: clamp_finite(self.bounce_damping, 1.0, 200.0, default_bounce_damping()),
            bezier: [
                clamp_finite(self.bezier[0], 0.0, 1.0, 0.0),
                clamp_finite(self.bezier[1], -2.0, 2.0, 0.0),
                clamp_finite(self.bezier[2], 0.0, 1.0, 0.0),
                clamp_finite(self.bezier[3], -2.0, 2.0, 1.0),
            ],
            duration_ms: self.duration_ms.min(1000),
            magnification_default: self.magnification_default,
            magnification_scale: clamp_finite(
                self.magnification_scale,
                MIN_MAGNIFICATION_SCALE,
                MAX_MAGNIFICATION_SCALE,
                default_magnification_scale(),
            ),
        }
    }

    /// Converts primary spring parameters into an [`ijad_core::SpringConfig`].
    #[must_use]
    pub fn primary_spring(&self) -> SpringConfig {
        let s = self.sanitized();
        SpringConfig::new(s.stiffness, s.damping, 1.0)
    }

    /// Converts launch-bounce spring parameters into an [`ijad_core::SpringConfig`].
    #[must_use]
    pub fn bounce_spring(&self) -> SpringConfig {
        let s = self.sanitized();
        SpringConfig::new(s.bounce_stiffness, s.bounce_damping, 1.0)
    }

    /// Converts bezier control points into an [`ijad_core::CubicBezier`].
    #[must_use]
    pub fn easing_bezier(&self) -> CubicBezier {
        let s = self.sanitized();
        CubicBezier::new(s.bezier[0], s.bezier[1], s.bezier[2], s.bezier[3])
    }
}

/// HIG chrome presentation idioms (indicators and tooltips).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct FlavourIdioms {
    /// Running indicator style on Dock items.
    #[serde(default)]
    pub indicator_style: IndicatorStyle,
    /// Tooltip container style.
    #[serde(default)]
    pub tooltip_style: TooltipStyle,
}

/// Complete color palette for either Dark or Light mode in `flavour.toml`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct FlavourPalette {
    /// Primary surface fill/tint (`#RRGGBB` or `#RRGGBBAA`).
    #[serde(with = "hex_color")]
    pub surface_tint: Rgba8,
    /// Elevated card/header surface (`None` derives from opaque `surface_tint`).
    #[serde(default, with = "hex_color::option")]
    pub surface_elevated: Option<Rgba8>,
    /// Opaque/semi-solid fallback used when Windows Transparency is OFF or Eco mode is active.
    #[serde(default, with = "hex_color::option")]
    pub surface_solid_fallback: Option<Rgba8>,
    /// Subtle hover fill overlay (`None` derives a mode-appropriate tint).
    #[serde(default, with = "hex_color::option")]
    pub hover_fill: Option<Rgba8>,
    /// Primary foreground text color.
    #[serde(with = "hex_color")]
    pub text_primary: Rgba8,
    /// Secondary / subtitle text color.
    #[serde(with = "hex_color")]
    pub text_secondary: Rgba8,
    /// Flavour-native HIG accent color.
    #[serde(with = "hex_color")]
    pub accent: Rgba8,
    /// Container border / rim stroke color.
    #[serde(with = "hex_color")]
    pub border: Rgba8,
    /// Protective contrast scrim rendered behind text/widgets on translucent surfaces over
    /// busy wallpapers (`None` derives from `surface_solid_fallback` at high opacity).
    #[serde(default, with = "hex_color::option")]
    pub scrim: Option<Rgba8>,
}

/// Paired Dark and Light palettes required by every flavour.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct FlavourPalettes {
    /// Dark mode palette.
    pub dark: FlavourPalette,
    /// Light mode palette.
    pub light: FlavourPalette,
}

/// Top-level declarative `flavour.toml` manifest (`TECHNICAL_DESIGN.md` Section 7.2).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FlavourManifest {
    /// Manifest schema version (currently `1`).
    pub schema_version: u32,
    /// Normalized slug identifier (`fluent`, `glass`, `adwaita`, `breeze`, or community slug).
    pub id: FlavourId,
    /// Human-readable display name.
    pub name: String,
    /// Author or maintainer attribution.
    #[serde(default)]
    pub author: String,
    /// SPDX license identifier (e.g., `"MPL-2.0"`).
    #[serde(default)]
    pub license: String,
    /// Corner radii, squircle smoothing, border width, and spacing grid.
    pub geometry: FlavourGeometry,
    /// Backdrop blur, saturation, luminosity, noise, specular rim, and Auto De-Float.
    pub material: FlavourMaterial,
    /// Typography and internal UI chrome SVG icon tokens.
    pub typography: FlavourTypography,
    /// Motion physics and magnification defaults.
    pub motion: FlavourMotion,
    /// HIG idioms for running indicators and tooltips.
    #[serde(default)]
    pub idioms: FlavourIdioms,
    /// Dark and Light mode color palettes.
    pub palette: FlavourPalettes,
}

impl FlavourManifest {
    /// Returns a sanitized copy with all numeric fields clamped to safe compositor ranges.
    #[must_use]
    pub fn sanitized(&self) -> Self {
        Self {
            schema_version: self.schema_version,
            id: self.id.clone(),
            name: self.name.trim().to_owned(),
            author: self.author.trim().to_owned(),
            license: self.license.trim().to_owned(),
            geometry: self.geometry.sanitized(),
            material: self.material.sanitized(),
            typography: self.typography.sanitized(),
            motion: self.motion.sanitized(),
            idioms: self.idioms,
            palette: self.palette,
        }
    }
}

const fn default_floating_gap() -> f32 {
    8.0
}

const fn default_border_width() -> f32 {
    1.0
}

const fn default_spacing_unit() -> f32 {
    4.0
}

const fn default_saturation() -> f32 {
    1.0
}

fn default_mono_font() -> String {
    "JetBrains Mono Variable".to_owned()
}

const fn default_base_font_size() -> f32 {
    14.0
}

const fn default_caption_font_size() -> f32 {
    12.0
}

const fn default_icon_stroke_width() -> f32 {
    1.5
}

const fn default_stiffness() -> f32 {
    380.0
}

const fn default_damping() -> f32 {
    28.0
}

const fn default_bounce_stiffness() -> f32 {
    260.0
}

const fn default_bounce_damping() -> f32 {
    22.0
}

const fn default_bezier() -> [f32; 4] {
    [0.0, 0.0, 0.0, 1.0]
}

const fn default_duration_ms() -> u16 {
    180
}

const fn default_magnification_scale() -> f32 {
    1.12
}
