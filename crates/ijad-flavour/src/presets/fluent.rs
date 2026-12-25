//! Official `Fluent` flavour preset (Windows 11 Fluent 2 Acrylic — default).
//!
//! Specification: `PRD.md` `FR-FLAVOURS-01` & `RESEARCH.md` Topic 101.

use ijad_core::{FlavourId, Rgba8};

use crate::model::{
    FLAVOUR_SCHEMA_VERSION, FlavourGeometry, FlavourIdioms, FlavourManifest, FlavourMaterial,
    FlavourMotion, FlavourPalette, FlavourPalettes, FlavourTypography, IconSetKind, IndicatorStyle,
    MotionKind, TooltipStyle,
};

/// Returns the built-in `Fluent` flavour manifest (Dark & Light palettes).
#[must_use]
pub fn fluent_manifest() -> FlavourManifest {
    FlavourManifest {
        schema_version: FLAVOUR_SCHEMA_VERSION,
        id: FlavourId::fluent(),
        name: "Fluent".to_owned(),
        author: "ItsJustADock Contributors".to_owned(),
        license: "MPL-2.0".to_owned(),
        geometry: FlavourGeometry {
            corner_radius_sm: 4.0,
            corner_radius_md: 8.0,
            corner_radius_lg: 12.0,
            corner_smoothing: 0.0,
            dock_floating_gap: 8.0,
            border_width: 1.0,
            spacing_unit: 4.0,
        },
        material: FlavourMaterial {
            blur_radius: 30.0,
            saturation: 1.0,
            luminosity_blend: true,
            specular_rim: false,
            noise_opacity: 0.02,
            auto_defloat_default: false,
        },
        typography: FlavourTypography {
            ui_font: "Segoe UI Variable".to_owned(),
            mono_font: "JetBrains Mono Variable".to_owned(),
            base_font_size: 14.0,
            caption_font_size: 12.0,
            icon_set: IconSetKind::FluentSystem,
            icon_stroke_width: 1.5,
        },
        motion: FlavourMotion {
            kind: MotionKind::Bezier,
            stiffness: 400.0,
            damping: 40.0,
            bounce_stiffness: 300.0,
            bounce_damping: 26.0,
            bezier: [0.0, 0.0, 0.0, 1.0],
            duration_ms: 200,
            magnification_default: false,
            magnification_scale: 1.12,
        },
        idioms: FlavourIdioms {
            indicator_style: IndicatorStyle::FluentPill,
            tooltip_style: TooltipStyle::StandardCard,
        },
        palette: FlavourPalettes {
            dark: FlavourPalette {
                surface_tint: Rgba8::rgba(0x20, 0x20, 0x20, 0xD9),
                surface_elevated: Some(Rgba8::rgb(0x2C, 0x2C, 0x2C)),
                surface_solid_fallback: Some(Rgba8::rgb(0x20, 0x20, 0x20)),
                hover_fill: Some(Rgba8::rgba(0xFF, 0xFF, 0xFF, 0x0F)),
                text_primary: Rgba8::rgb(0xFF, 0xFF, 0xFF),
                text_secondary: Rgba8::rgb(0xC5, 0xC5, 0xC5),
                accent: Rgba8::rgb(0x60, 0xCD, 0xFF),
                border: Rgba8::rgba(0xFF, 0xFF, 0xFF, 0x1A),
                scrim: Some(Rgba8::rgba(0x1C, 0x1C, 0x1C, 0xE0)),
            },
            light: FlavourPalette {
                surface_tint: Rgba8::rgba(0xF3, 0xF3, 0xF3, 0xD9),
                surface_elevated: Some(Rgba8::rgb(0xFF, 0xFF, 0xFF)),
                surface_solid_fallback: Some(Rgba8::rgb(0xF3, 0xF3, 0xF3)),
                hover_fill: Some(Rgba8::rgba(0x00, 0x00, 0x00, 0x0A)),
                text_primary: Rgba8::rgb(0x1A, 0x1A, 0x1A),
                text_secondary: Rgba8::rgb(0x5A, 0x5A, 0x5A),
                accent: Rgba8::rgb(0x00, 0x5F, 0xB8),
                border: Rgba8::rgba(0x00, 0x00, 0x00, 0x14),
                scrim: Some(Rgba8::rgba(0xF3, 0xF3, 0xF3, 0xE6)),
            },
        },
    }
}
