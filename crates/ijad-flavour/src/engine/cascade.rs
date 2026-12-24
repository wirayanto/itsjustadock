//! Five-layer Flavour Token Inheritance Cascade (`TECHNICAL_DESIGN.md` Section 4.1).
//!
//! Resolves tokens deterministically into an immutable [`Arc<ResolvedTheme>`]:
//! 1. **Layer 0** — Compiled Engine Defaults (guaranteed non-failing `Fluent` baseline).
//! 2. **Layer 1** — Active Flavour (`flavour.toml` built-in or validated community pack).
//! 3. **Layer 2** — Reactive OS State (Dark/Light, Windows Accent, High Contrast,
//!    Reduced Motion, Transparency Effects, Battery Saver).
//! 4. **Layer 3** — Global User Overrides (`theme.toml` mix-and-match toggles).
//! 5. **Layer 4** — Per-Module / Per-Dock Overrides (independent multi-monitor Docks,
//!    Zones, or Widgets).

use std::sync::Arc;

use ijad_core::{
    AccentSource, ColorMode, FlavourId, OsAppearanceState, ResolvedColorMode, Rgba8,
    best_contrasting_text,
};

use crate::model::{
    FlavourManifest, FlavourPalette, MAX_BLUR_RADIUS_DIP, MAX_CORNER_RADIUS_DIP,
    MAX_FLOATING_GAP_DIP, MAX_FONT_SIZE_DIP, MAX_ICON_STROKE_WIDTH, MAX_MAGNIFICATION_SCALE,
    MAX_NOISE_OPACITY, MAX_SATURATION, MIN_FONT_SIZE_DIP, MIN_ICON_STROKE_WIDTH,
    MIN_MAGNIFICATION_SCALE, MIN_SATURATION, ResolvedAccessibility, ResolvedGeometry,
    ResolvedMaterial, ResolvedMotion, ResolvedPalette, ResolvedTheme, ResolvedTypography,
    ThemeOverrides, clamp_finite,
};
use crate::presets::FlavourRegistry;

/// Maximum transition duration in milliseconds permitted under Windows Reduced Motion
/// (`TECHNICAL_DESIGN.md` Section 4.1: `0–80 ms` instant/crossfade).
pub const REDUCED_MOTION_MAX_DURATION_MS: u16 = 80;

/// Mandatory border thickness in DIPs under Windows High Contrast mode.
pub const HIGH_CONTRAST_BORDER_WIDTH_DIP: f32 = 2.0;

/// Minimum surface tint alpha applied during Transparency OFF / Eco fallback (`~95%` solid).
const ECO_FALLBACK_MIN_ALPHA: u8 = 242;

/// Input parameters for a deterministic 5-layer theme resolution pass.
#[derive(Debug, Clone)]
pub struct ThemeResolveInput<'a> {
    /// Active flavour registry containing built-in presets and optional custom packs.
    pub registry: &'a FlavourRegistry,
    /// Primary active flavour ID from `app.toml`.
    pub active_flavour: &'a FlavourId,
    /// User Dark/Light/Auto preference from `app.toml`.
    pub color_mode: ColorMode,
    /// Accent color policy from `app.toml`.
    pub accent_source: AccentSource,
    /// Layer 2 reactive Windows 11 appearance, accessibility, and power snapshot.
    pub os_state: &'a OsAppearanceState,
    /// Layer 3 global mix-and-match user overrides from `theme.toml`.
    pub global_overrides: &'a ThemeOverrides,
    /// Layer 4 per-module or per-Dock overrides.
    pub module_overrides: &'a ThemeOverrides,
}

/// Resolves all 5 layers into an immutable, render-ready [`Arc<ResolvedTheme>`].
///
/// Missing flavour IDs fall back transparently to Layer 0 compiled engine defaults.
/// Mandatory OS accessibility guards (High Contrast, Transparency OFF, Eco Battery
/// Saver, Reduced Motion) are always enforced so user/module overrides cannot break
/// system accessibility invariants.
#[must_use]
pub fn resolve_theme(input: &ThemeResolveInput<'_>) -> Arc<ResolvedTheme> {
    // Layer 0 + Layer 1: resolve effective flavour ID (Layer 4 -> Layer 3 -> app.toml)
    // and fall back safely to Layer 0 compiled defaults if absent.
    let target_id = input
        .module_overrides
        .flavour_id
        .as_ref()
        .or(input.global_overrides.flavour_id.as_ref())
        .unwrap_or(input.active_flavour);

    let manifest = input.registry.get_or_fallback(target_id);
    resolve_manifest(
        &manifest,
        input.color_mode,
        input.accent_source,
        input.os_state,
        input.global_overrides,
        input.module_overrides,
    )
}

/// Resolves a specific [`FlavourManifest`] directly through Layers 2, 3, and 4
/// into an immutable [`Arc<ResolvedTheme>`].
#[must_use]
pub fn resolve_manifest(
    manifest: &FlavourManifest,
    color_mode: ColorMode,
    accent_source: AccentSource,
    os_state: &OsAppearanceState,
    global_overrides: &ThemeOverrides,
    module_overrides: &ThemeOverrides,
) -> Arc<ResolvedTheme> {
    let base = manifest.sanitized();

    // Resolve ColorMode preference (Layer 4 -> Layer 3 -> app.toml) against Layer 2 OS mode.
    let effective_mode_pref = module_overrides
        .color_mode
        .or(global_overrides.color_mode)
        .unwrap_or(color_mode);
    let resolved_color_mode = effective_mode_pref.resolve(os_state.color_mode);

    // Select Dark or Light palette from Layer 1.
    let raw_palette = match resolved_color_mode {
        ResolvedColorMode::Dark => base.palette.dark,
        ResolvedColorMode::Light => base.palette.light,
    };

    // Resolve AccentSource (Layer 4 -> Layer 3 -> app.toml).
    let effective_accent_source = module_overrides
        .accent_source
        .or(global_overrides.accent_source)
        .unwrap_or(accent_source);
    let accent = match effective_accent_source {
        AccentSource::FollowWindows => os_state.accent_color.with_alpha(255),
        AccentSource::FlavourNative => raw_palette.accent.with_alpha(255),
        AccentSource::Custom(custom) => custom.with_alpha(255),
    };

    let mut palette = build_resolved_palette(&raw_palette, resolved_color_mode, accent);

    // Layer 1 base geometry, material, typography, motion, idioms.
    let mut geometry = ResolvedGeometry {
        corner_radius_sm: base.geometry.corner_radius_sm,
        corner_radius_md: base.geometry.corner_radius_md,
        corner_radius_lg: base.geometry.corner_radius_lg,
        corner_smoothing: base.geometry.corner_smoothing,
        dock_floating_gap: base.geometry.dock_floating_gap,
        border_width: base.geometry.border_width,
        spacing_unit: base.geometry.spacing_unit,
    };

    let mut material = ResolvedMaterial {
        blur_radius: base.material.blur_radius,
        use_host_backdrop: base.material.blur_radius > 0.0,
        saturation: base.material.saturation,
        luminosity_blend: base.material.luminosity_blend,
        specular_rim: base.material.specular_rim,
        noise_opacity: base.material.noise_opacity,
        auto_defloat: base.material.auto_defloat_default,
    };

    let mut typography = ResolvedTypography {
        requires_private_ui_font: font_requires_private_loader(&base.typography.ui_font),
        ui_font: base.typography.ui_font.clone(),
        mono_font: base.typography.mono_font.clone(),
        base_font_size: base.typography.base_font_size,
        caption_font_size: base.typography.caption_font_size,
        icon_set: base.typography.icon_set,
        icon_stroke_width: base.typography.icon_stroke_width,
    };

    let mut motion = ResolvedMotion {
        kind: base.motion.kind,
        primary_spring: base.motion.primary_spring(),
        bounce_spring: base.motion.bounce_spring(),
        easing_bezier: base.motion.easing_bezier(),
        duration_ms: base.motion.duration_ms,
        magnification_enabled: base.motion.magnification_default,
        magnification_scale: base.motion.magnification_scale,
    };

    let mut indicator_style = base.idioms.indicator_style;
    let mut tooltip_style = base.idioms.tooltip_style;

    // Layer 3 (global theme.toml) then Layer 4 (per-module/per-Dock) overrides.
    for overrides in [global_overrides, module_overrides] {
        apply_overrides(
            overrides,
            &mut geometry,
            &mut material,
            &mut typography,
            &mut motion,
            &mut indicator_style,
            &mut tooltip_style,
        );
    }

    // Mandatory Layer 2 OS accessibility & eco-mode enforcement (non-bypassable).
    let eco_on_battery_saver = module_overrides
        .eco_on_battery_saver
        .or(global_overrides.eco_on_battery_saver)
        .unwrap_or(true);

    let mut accessibility = ResolvedAccessibility {
        high_contrast: os_state.high_contrast,
        reduced_motion: os_state.reduced_motion,
        eco_transparency_fallback: false,
    };

    if os_state.high_contrast {
        let hc = os_state.high_contrast_palette.unwrap_or_default();
        palette = ResolvedPalette {
            surface_tint: hc.window_bg.with_alpha(255),
            surface_elevated: hc.window_bg.with_alpha(255),
            surface_solid: hc.window_bg.with_alpha(255),
            hover_fill: hc.highlight.with_alpha(255),
            text_primary: hc.window_text.with_alpha(255),
            text_secondary: hc.window_text.with_alpha(255),
            accent: hc.highlight.with_alpha(255),
            accent_text: hc.highlight_text.with_alpha(255),
            border: hc.border.with_alpha(255),
            scrim: hc.window_bg.with_alpha(255),
        };
        material.blur_radius = 0.0;
        material.use_host_backdrop = false;
        material.luminosity_blend = false;
        material.specular_rim = false;
        material.noise_opacity = 0.0;
        geometry.border_width = HIGH_CONTRAST_BORDER_WIDTH_DIP;
    } else if !os_state.transparency_enabled || (os_state.battery_saver && eco_on_battery_saver) {
        accessibility.eco_transparency_fallback = true;
        material.blur_radius = 0.0;
        material.use_host_backdrop = false;
        material.luminosity_blend = false;
        material.noise_opacity = 0.0;
        // Elevate translucent tint to a semi-solid frosted card while preserving
        // corner smoothing (Squircle / RoundedRect) and subtle rim accents.
        let eco_alpha = palette.surface_solid.a.max(ECO_FALLBACK_MIN_ALPHA);
        palette.surface_tint = palette.surface_solid.with_alpha(eco_alpha);
    } else {
        material.use_host_backdrop = material.blur_radius > 0.0;
    }

    if os_state.reduced_motion {
        motion.magnification_enabled = false;
        motion.duration_ms = motion.duration_ms.min(REDUCED_MOTION_MAX_DURATION_MS);
    }

    Arc::new(ResolvedTheme {
        flavour_id: base.id,
        flavour_name: base.name,
        color_mode: resolved_color_mode,
        palette,
        geometry,
        material,
        typography,
        motion,
        indicator_style,
        tooltip_style,
        accessibility,
    })
}

fn build_resolved_palette(
    raw: &FlavourPalette,
    mode: ResolvedColorMode,
    accent: Rgba8,
) -> ResolvedPalette {
    let surface_solid = raw
        .surface_solid_fallback
        .unwrap_or_else(|| raw.surface_tint.with_alpha(255));
    let surface_elevated = raw
        .surface_elevated
        .unwrap_or_else(|| surface_solid.with_alpha(255));
    let hover_fill = raw.hover_fill.unwrap_or(match mode {
        ResolvedColorMode::Dark => Rgba8::rgba(255, 255, 255, 18),
        ResolvedColorMode::Light => Rgba8::rgba(0, 0, 0, 12),
    });
    let scrim = raw.scrim.unwrap_or_else(|| surface_solid.with_alpha(220));
    let accent_text = best_contrasting_text(accent, Rgba8::WHITE, Rgba8::BLACK);

    ResolvedPalette {
        surface_tint: raw.surface_tint,
        surface_elevated,
        surface_solid,
        hover_fill,
        text_primary: raw.text_primary,
        text_secondary: raw.text_secondary,
        accent,
        accent_text,
        border: raw.border,
        scrim,
    }
}

fn apply_overrides(
    overrides: &ThemeOverrides,
    geometry: &mut ResolvedGeometry,
    material: &mut ResolvedMaterial,
    typography: &mut ResolvedTypography,
    motion: &mut ResolvedMotion,
    indicator_style: &mut crate::model::IndicatorStyle,
    tooltip_style: &mut crate::model::TooltipStyle,
) {
    if let Some(blur) = overrides.blur_radius {
        material.blur_radius = clamp_finite(blur, 0.0, MAX_BLUR_RADIUS_DIP, material.blur_radius);
        material.use_host_backdrop = material.blur_radius > 0.0;
    }
    if let Some(sat) = overrides.saturation {
        material.saturation =
            clamp_finite(sat, MIN_SATURATION, MAX_SATURATION, material.saturation);
    }
    if let Some(lum) = overrides.luminosity_blend {
        material.luminosity_blend = lum;
    }
    if let Some(rim) = overrides.specular_rim {
        material.specular_rim = rim;
    }
    if let Some(noise) = overrides.noise_opacity {
        material.noise_opacity =
            clamp_finite(noise, 0.0, MAX_NOISE_OPACITY, material.noise_opacity);
    }
    if let Some(defloat) = overrides.auto_defloat {
        material.auto_defloat = defloat;
    }
    if let Some(smoothing) = overrides.corner_smoothing {
        geometry.corner_smoothing = clamp_finite(smoothing, 0.0, 1.0, geometry.corner_smoothing);
    }
    if let Some(r_sm) = overrides.corner_radius_sm {
        geometry.corner_radius_sm =
            clamp_finite(r_sm, 0.0, MAX_CORNER_RADIUS_DIP, geometry.corner_radius_sm);
    }
    if let Some(r_md) = overrides.corner_radius_md {
        geometry.corner_radius_md =
            clamp_finite(r_md, 0.0, MAX_CORNER_RADIUS_DIP, geometry.corner_radius_md);
    }
    if let Some(r_lg) = overrides.corner_radius_lg {
        geometry.corner_radius_lg =
            clamp_finite(r_lg, 0.0, MAX_CORNER_RADIUS_DIP, geometry.corner_radius_lg);
    }
    if let Some(gap) = overrides.dock_floating_gap {
        geometry.dock_floating_gap =
            clamp_finite(gap, 0.0, MAX_FLOATING_GAP_DIP, geometry.dock_floating_gap);
    }
    if let Some(ref font) = overrides.ui_font {
        let trimmed = font.trim();
        if !trimmed.is_empty() {
            typography.ui_font = trimmed.to_owned();
            typography.requires_private_ui_font = font_requires_private_loader(trimmed);
        }
    }
    if let Some(ref font) = overrides.mono_font {
        let trimmed = font.trim();
        if !trimmed.is_empty() {
            typography.mono_font = trimmed.to_owned();
        }
    }
    if let Some(size) = overrides.base_font_size {
        typography.base_font_size = clamp_finite(
            size,
            MIN_FONT_SIZE_DIP,
            MAX_FONT_SIZE_DIP,
            typography.base_font_size,
        );
    }
    if let Some(icon_set) = overrides.icon_set {
        typography.icon_set = icon_set;
    }
    if let Some(stroke) = overrides.icon_stroke_width {
        typography.icon_stroke_width = clamp_finite(
            stroke,
            MIN_ICON_STROKE_WIDTH,
            MAX_ICON_STROKE_WIDTH,
            typography.icon_stroke_width,
        );
    }
    if let Some(indicator) = overrides.indicator_style {
        *indicator_style = indicator;
    }
    if let Some(tooltip) = overrides.tooltip_style {
        *tooltip_style = tooltip;
    }
    if let Some(mag_enabled) = overrides.magnification_enabled {
        motion.magnification_enabled = mag_enabled;
    }
    if let Some(mag_scale) = overrides.magnification_scale {
        motion.magnification_scale = clamp_finite(
            mag_scale,
            MIN_MAGNIFICATION_SCALE,
            MAX_MAGNIFICATION_SCALE,
            motion.magnification_scale,
        );
    }
}

/// Returns `true` if `font_family` is a bundled private OFL font requiring lazy
/// in-memory WOFF2 loading via `IDWriteFactory5`, or `false` for OS-native fonts
/// such as `Segoe UI Variable` (`0 MB` overhead when `Fluent` is active).
#[must_use]
pub fn font_requires_private_loader(font_family: &str) -> bool {
    let normalized = font_family.trim().to_ascii_lowercase();
    !matches!(
        normalized.as_str(),
        "segoe ui variable" | "segoe ui" | "consolas" | "cascadia mono" | "cascadia code"
    )
}
