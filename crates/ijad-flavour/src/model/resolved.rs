//! Immutable, render-ready [`ResolvedTheme`] produced by the 5-layer Flavour
//! cascade (`Arc<ResolvedTheme>`).
//!
//! Zero parsing or allocation happens on the render hot path: `ijad-gfx`,
//! `ijad-dock`, `ijad-zones`, and `ijad-widgets` hold an `Arc<ResolvedTheme>`
//! and swap it atomically in `< 100 ms` on live Flavour changes.

use ijad_core::{CubicBezier, FlavourId, ResolvedColorMode, Rgba8, SpringConfig};
use serde::{Deserialize, Serialize};

use crate::model::hex_color;
use crate::model::manifest::{IconSetKind, IndicatorStyle, MotionKind, TooltipStyle};

/// Fully resolved color tokens ready for Direct2D / Composition and Luau `flavour.colors`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct ResolvedPalette {
    /// Effective surface fill/tint applied over backdrop (or solid surface when blur is off).
    #[serde(with = "hex_color")]
    pub surface_tint: Rgba8,
    /// Elevated card / Zone header surface color.
    #[serde(with = "hex_color")]
    pub surface_elevated: Rgba8,
    /// Opaque / high-opacity fallback surface (used for eco mode and contrast reference).
    #[serde(with = "hex_color")]
    pub surface_solid: Rgba8,
    /// Subtle hover overlay fill.
    #[serde(with = "hex_color")]
    pub hover_fill: Rgba8,
    /// Primary text foreground color.
    #[serde(with = "hex_color")]
    pub text_primary: Rgba8,
    /// Secondary / metadata text foreground color.
    #[serde(with = "hex_color")]
    pub text_secondary: Rgba8,
    /// Active accent color (resolved from Windows Accent, Flavour Native, Custom, or High Contrast).
    #[serde(with = "hex_color")]
    pub accent: Rgba8,
    /// High-contrast foreground color guaranteed legible on top of `accent`.
    #[serde(with = "hex_color")]
    pub accent_text: Rgba8,
    /// Border / elevation stroke color.
    #[serde(with = "hex_color")]
    pub border: Rgba8,
    /// Protective scrim color behind translucent Zone labels and Widgets over busy wallpapers.
    #[serde(with = "hex_color")]
    pub scrim: Rgba8,
}

/// Resolved corner radii, smoothing, border thickness, and grid spacing tokens.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct ResolvedGeometry {
    /// Small control radius in DIPs.
    pub corner_radius_sm: f32,
    /// Medium card/widget radius in DIPs.
    pub corner_radius_md: f32,
    /// Large capsule/Dock radius in DIPs.
    pub corner_radius_lg: f32,
    /// Corner smoothing in `0.0..=1.0` (`0.0` = `CompositionRoundedRectangleGeometry` fast path).
    pub corner_smoothing: f32,
    /// Floating Dock gap from screen edge in DIPs.
    pub dock_floating_gap: f32,
    /// Border thickness in DIPs (`2.0` under OS High Contrast).
    pub border_width: f32,
    /// Base spacing unit in DIPs (e.g., `4.0`).
    pub spacing_unit: f32,
}

impl ResolvedGeometry {
    /// Returns `true` when `ijad-gfx` can use the fast `CompositionRoundedRectangleGeometry`
    /// clip path instead of a G2 Squircle `CompositionPathGeometry`.
    #[must_use]
    pub fn uses_rounded_rect_fast_path(self) -> bool {
        self.corner_smoothing <= f32::EPSILON
    }
}

/// Resolved composition material tokens.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct ResolvedMaterial {
    /// Effective Gaussian blur radius in DIPs (`0.0` when `Adwaita`, High Contrast, or Eco/Transparency OFF).
    pub blur_radius: f32,
    /// `true` when `blur_radius > 0.0` and `HostBackdropBrush` should be created.
    pub use_host_backdrop: bool,
    /// Backdrop saturation boost multiplier.
    pub saturation: f32,
    /// Enables Fluent Acrylic luminosity blend.
    pub luminosity_blend: bool,
    /// Enables Glass diagonal Direct2D specular rim (`false` under High Contrast).
    pub specular_rim: bool,
    /// Tiled Acrylic noise opacity (`0.0` under High Contrast).
    pub noise_opacity: f32,
    /// Enables Breeze-style Auto De-Float when a maximized window touches the Dock.
    pub auto_defloat: bool,
}

/// Resolved typography and internal SVG chrome icon tokens.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ResolvedTypography {
    /// Active UI font family name.
    pub ui_font: String,
    /// Active monospace tabular font family name.
    pub mono_font: String,
    /// Body text font size in DIPs.
    pub base_font_size: f32,
    /// Caption / secondary text font size in DIPs.
    pub caption_font_size: f32,
    /// Active internal SVG chrome icon pack.
    pub icon_set: IconSetKind,
    /// Stroke width for stroke-based SVG icon packs (`Lucide`).
    pub icon_stroke_width: f32,
    /// Whether `ui_font` requires lazy in-memory WOFF2 private font loading
    /// (`false` for OS-native `Segoe UI Variable`, `true` for bundled OFL fonts).
    pub requires_private_ui_font: bool,
}

/// Resolved animation and magnification tokens.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct ResolvedMotion {
    /// Active animation primitive (`Spring` or `Bezier`).
    pub kind: MotionKind,
    /// Primary damped spring configuration.
    pub primary_spring: SpringConfig,
    /// Launch bounce spring configuration.
    pub bounce_spring: SpringConfig,
    /// Parametric cubic-bezier curve.
    pub easing_bezier: CubicBezier,
    /// Effective transition duration in milliseconds (clamped `<= 80 ms` under Reduced Motion).
    pub duration_ms: u16,
    /// Whether Dock magnification wave is active (forced `false` under Reduced Motion).
    pub magnification_enabled: bool,
    /// Peak magnification scale factor (`1.0` when disabled).
    pub magnification_scale: f32,
}

/// Accessibility and power-saving state flags enforced by Layer 2 of the cascade.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct ResolvedAccessibility {
    /// Windows High Contrast mode active (`SPI_GETHIGHCONTRAST`).
    pub high_contrast: bool,
    /// Windows Reduced Motion active (`!AnimationsEnabled`).
    pub reduced_motion: bool,
    /// Backdrop blur downgraded to solid/semi-solid surfaces due to Transparency OFF or Battery Saver.
    pub eco_transparency_fallback: bool,
}

/// Complete, immutable desktop theme snapshot shared across Dock, Zones, Widgets,
/// Direct2D/Composition (`ijad-gfx`), and frozen Luau `flavour.*` tables via `Arc<ResolvedTheme>`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ResolvedTheme {
    /// Active flavour identifier (`fluent`, `glass`, `adwaita`, `breeze`, or community slug).
    pub flavour_id: FlavourId,
    /// Display name of the active flavour.
    pub flavour_name: String,
    /// Resolved Dark or Light mode.
    pub color_mode: ResolvedColorMode,
    /// Resolved color palette.
    pub palette: ResolvedPalette,
    /// Resolved geometry and corner tokens.
    pub geometry: ResolvedGeometry,
    /// Resolved surface material tokens.
    pub material: ResolvedMaterial,
    /// Resolved typography and icon chrome tokens.
    pub typography: ResolvedTypography,
    /// Resolved motion physics and magnification tokens.
    pub motion: ResolvedMotion,
    /// Running indicator style.
    pub indicator_style: IndicatorStyle,
    /// Tooltip presentation style.
    pub tooltip_style: TooltipStyle,
    /// Enforced OS accessibility & eco-mode flags.
    pub accessibility: ResolvedAccessibility,
}

impl ResolvedTheme {
    /// Returns the opaque effective background color against which primary and
    /// secondary UI text should be evaluated for contrast.
    ///
    /// - When `use_host_backdrop` is `false` (matte `Adwaita`, High Contrast, or
    ///   Transparency OFF / Eco fallback), the surface is rendered directly using
    ///   `surface_tint` composited over `surface_solid`.
    /// - When `use_host_backdrop` is `true` and `surface_tint` is highly translucent
    ///   (such as `Glass`), the nominal background is `surface_tint` composited over
    ///   `surface_solid` (while worst-case wallpaper checks use [`ResolvedPalette::scrim`]).
    #[must_use]
    pub fn effective_surface_background(&self) -> Rgba8 {
        self.palette
            .surface_tint
            .blend_over(self.palette.surface_solid.with_alpha(255))
            .with_alpha(255)
    }

    /// Returns `true` when the active surface relies on translucent backdrop blur
    /// and therefore needs [`ResolvedPalette::scrim`] protection behind text over
    /// arbitrary/busy wallpapers.
    #[must_use]
    pub fn requires_adaptive_scrim(&self) -> bool {
        self.material.use_host_backdrop && self.palette.surface_tint.a < 210
    }
}
