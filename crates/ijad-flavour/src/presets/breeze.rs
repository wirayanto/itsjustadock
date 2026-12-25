//! Official `Breeze` flavour baseline preset (high-density frosted panels with
//! crisp 1px outlines, `Noto Sans Variable`, outer-edge accent bars, and
//! Floating Panel Auto De-Float enabled by default).
//!
//! Specification: `PRD.md` `FR-FLAVOURS-01` & `RESEARCH.md` Topic 104.

use ijad_core::{FlavourId, Rgba8};

use crate::model::{
    FLAVOUR_SCHEMA_VERSION, FlavourGeometry, FlavourIdioms, FlavourManifest, FlavourMaterial,
    FlavourMotion, FlavourPalette, FlavourPalettes, FlavourTypography, IconSetKind, IndicatorStyle,
    MotionKind, TooltipStyle,
};

/// Returns the built-in `Breeze` flavour manifest (Dark & Light palettes).
#[must_use]
pub fn breeze_manifest() -> FlavourManifest {
    FlavourManifest {
        schema_version: FLAVOUR_SCHEMA_VERSION,
        id: FlavourId::breeze(),
        name: "Breeze".to_owned(),
        author: "ItsJustADock Contributors".to_owned(),
        license: "MPL-2.0".to_owned(),
        geometry: FlavourGeometry {
            corner_radius_sm: 5.0,
            corner_radius_md: 8.0,
            corner_radius_lg: 10.0,
            corner_smoothing: 0.0,
            dock_floating_gap: 8.0,
            border_width: 1.0,
            spacing_unit: 4.0,
        },
        material: FlavourMaterial {
            blur_radius: 14.0,
            saturation: 1.0,
            luminosity_blend: false,
            specular_rim: false,
            noise_opacity: 0.0,
            auto_defloat_default: true,
        },
        typography: FlavourTypography {
            ui_font: "Noto Sans Variable".to_owned(),
            mono_font: "JetBrains Mono Variable".to_owned(),
            base_font_size: 13.5,
            caption_font_size: 11.5,
            icon_set: IconSetKind::Lucide,
            icon_stroke_width: 1.25,
        },
        motion: FlavourMotion {
            kind: MotionKind::Bezier,
            stiffness: 420.0,
            damping: 38.0,
            bounce_stiffness: 320.0,
            bounce_damping: 28.0,
            bezier: [0.1, 0.9, 0.2, 1.0],
            duration_ms: 160,
            magnification_default: false,
            magnification_scale: 1.15,
        },
        idioms: FlavourIdioms {
            indicator_style: IndicatorStyle::OuterEdgeBar,
            tooltip_style: TooltipStyle::StandardCard,
        },
        palette: FlavourPalettes {
            dark: FlavourPalette {
                surface_tint: Rgba8::rgba(0x23, 0x26, 0x29, 0xD9),
                surface_elevated: Some(Rgba8::rgb(0x1B, 0x1E, 0x20)),
                surface_solid_fallback: Some(Rgba8::rgb(0x23, 0x26, 0x29)),
                hover_fill: Some(Rgba8::rgba(0x3D, 0xAE, 0xE9, 0x24)),
                text_primary: Rgba8::rgb(0xEF, 0xF0, 0xF1),
                text_secondary: Rgba8::rgb(0xBD, 0xC3, 0xC7),
                accent: Rgba8::rgb(0x3D, 0xAE, 0xE9),
                border: Rgba8::rgb(0x61, 0x65, 0x69),
                scrim: Some(Rgba8::rgba(0x1B, 0x1E, 0x20, 0xE6)),
            },
            light: FlavourPalette {
                surface_tint: Rgba8::rgba(0xEF, 0xF0, 0xF1, 0xD9),
                surface_elevated: Some(Rgba8::rgb(0xFC, 0xFC, 0xFC)),
                surface_solid_fallback: Some(Rgba8::rgb(0xEF, 0xF0, 0xF1)),
                hover_fill: Some(Rgba8::rgba(0x3D, 0xAE, 0xE9, 0x24)),
                text_primary: Rgba8::rgb(0x23, 0x26, 0x29),
                text_secondary: Rgba8::rgb(0x52, 0x57, 0x5C),
                accent: Rgba8::rgb(0x3D, 0xAE, 0xE9),
                border: Rgba8::rgb(0xBD, 0xC3, 0xC7),
                scrim: Some(Rgba8::rgba(0xEF, 0xF0, 0xF1, 0xEB)),
            },
        },
    }
}
