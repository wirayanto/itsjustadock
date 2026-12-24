//! Official `Adwaita` flavour baseline preset (calm matte high-legibility cards
//! with zero backdrop blur by default, `Inter Variable`, and critically damped springs).
//!
//! Specification: `PRD.md` `FR-FLAVOURS-01` & `RESEARCH.md` Topic 103.

use ijad_core::{FlavourId, Rgba8};

use crate::model::{
    FLAVOUR_SCHEMA_VERSION, FlavourGeometry, FlavourIdioms, FlavourManifest, FlavourMaterial,
    FlavourMotion, FlavourPalette, FlavourPalettes, FlavourTypography, IconSetKind, IndicatorStyle,
    MotionKind, TooltipStyle,
};

/// Returns the built-in `Adwaita` flavour manifest (Dark & Light palettes).
#[must_use]
pub fn adwaita_manifest() -> FlavourManifest {
    FlavourManifest {
        schema_version: FLAVOUR_SCHEMA_VERSION,
        id: FlavourId::adwaita(),
        name: "Adwaita".to_owned(),
        author: "ItsJustADock Contributors".to_owned(),
        license: "MPL-2.0".to_owned(),
        geometry: FlavourGeometry {
            corner_radius_sm: 6.0,
            corner_radius_md: 12.0,
            corner_radius_lg: 18.0,
            corner_smoothing: 0.0,
            dock_floating_gap: 10.0,
            border_width: 1.0,
            spacing_unit: 4.0,
        },
        material: FlavourMaterial {
            blur_radius: 0.0,
            saturation: 1.0,
            luminosity_blend: false,
            specular_rim: false,
            noise_opacity: 0.0,
            auto_defloat_default: false,
        },
        typography: FlavourTypography {
            ui_font: "Inter Variable".to_owned(),
            mono_font: "JetBrains Mono Variable".to_owned(),
            base_font_size: 14.0,
            caption_font_size: 12.0,
            icon_set: IconSetKind::Lucide,
            icon_stroke_width: 2.0,
        },
        motion: FlavourMotion {
            kind: MotionKind::Spring,
            stiffness: 420.0,
            damping: 41.0,
            bounce_stiffness: 420.0,
            bounce_damping: 41.0,
            bezier: [0.2, 0.0, 0.0, 1.0],
            duration_ms: 200,
            magnification_default: false,
            magnification_scale: 1.10,
        },
        idioms: FlavourIdioms {
            indicator_style: IndicatorStyle::Dot,
            tooltip_style: TooltipStyle::StandardCard,
        },
        palette: FlavourPalettes {
            dark: FlavourPalette {
                surface_tint: Rgba8::rgba(0x22, 0x22, 0x26, 0xF5),
                surface_elevated: Some(Rgba8::rgb(0x30, 0x30, 0x34)),
                surface_solid_fallback: Some(Rgba8::rgb(0x22, 0x22, 0x26)),
                hover_fill: Some(Rgba8::rgba(0xFF, 0xFF, 0xFF, 0x12)),
                text_primary: Rgba8::rgb(0xFF, 0xFF, 0xFF),
                text_secondary: Rgba8::rgb(0xC0, 0xC0, 0xC6),
                accent: Rgba8::rgb(0x35, 0x84, 0xE4),
                border: Rgba8::rgba(0xFF, 0xFF, 0xFF, 0x1F),
                scrim: Some(Rgba8::rgba(0x22, 0x22, 0x26, 0xF5)),
            },
            light: FlavourPalette {
                surface_tint: Rgba8::rgba(0xFA, 0xFA, 0xFA, 0xF5),
                surface_elevated: Some(Rgba8::rgb(0xFF, 0xFF, 0xFF)),
                surface_solid_fallback: Some(Rgba8::rgb(0xFA, 0xFA, 0xFA)),
                hover_fill: Some(Rgba8::rgba(0x00, 0x00, 0x00, 0x0D)),
                text_primary: Rgba8::rgb(0x1E, 0x1E, 0x22),
                text_secondary: Rgba8::rgb(0x55, 0x55, 0x5B),
                accent: Rgba8::rgb(0x35, 0x84, 0xE4),
                border: Rgba8::rgba(0x00, 0x00, 0x00, 0x1A),
                scrim: Some(Rgba8::rgba(0xFA, 0xFA, 0xFA, 0xF5)),
            },
        },
    }
}
