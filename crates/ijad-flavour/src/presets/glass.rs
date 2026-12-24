//! Official `Glass` flavour baseline preset (translucent G2 Squircle glass with
//! diagonal specular rim, parabolic magnification, and protective adaptive scrim).
//!
//! Specification: `PRD.md` `FR-FLAVOURS-01`, `TECHNICAL_DESIGN.md` Section 7.2,
//! and `RESEARCH.md` Topic 102.

use ijad_core::{FlavourId, Rgba8};

use crate::model::{
    FLAVOUR_SCHEMA_VERSION, FlavourGeometry, FlavourIdioms, FlavourManifest, FlavourMaterial,
    FlavourMotion, FlavourPalette, FlavourPalettes, FlavourTypography, IconSetKind, IndicatorStyle,
    MotionKind, TooltipStyle,
};

/// Returns the built-in `Glass` flavour manifest (Dark & Light palettes).
#[must_use]
pub fn glass_manifest() -> FlavourManifest {
    FlavourManifest {
        schema_version: FLAVOUR_SCHEMA_VERSION,
        id: FlavourId::glass(),
        name: "Glass".to_owned(),
        author: "ItsJustADock Contributors".to_owned(),
        license: "MPL-2.0".to_owned(),
        geometry: FlavourGeometry {
            corner_radius_sm: 8.0,
            corner_radius_md: 14.0,
            corner_radius_lg: 20.0,
            corner_smoothing: 0.6,
            dock_floating_gap: 10.0,
            border_width: 1.0,
            spacing_unit: 4.0,
        },
        material: FlavourMaterial {
            blur_radius: 28.0,
            saturation: 1.35,
            luminosity_blend: false,
            specular_rim: true,
            noise_opacity: 0.0,
            auto_defloat_default: false,
        },
        typography: FlavourTypography {
            ui_font: "Inter Variable".to_owned(),
            mono_font: "JetBrains Mono Variable".to_owned(),
            base_font_size: 14.0,
            caption_font_size: 12.0,
            icon_set: IconSetKind::Lucide,
            icon_stroke_width: 1.5,
        },
        motion: FlavourMotion {
            kind: MotionKind::Spring,
            stiffness: 380.0,
            damping: 28.0,
            bounce_stiffness: 260.0,
            bounce_damping: 22.0,
            bezier: [0.22, 1.0, 0.36, 1.0],
            duration_ms: 220,
            magnification_default: true,
            magnification_scale: 1.55,
        },
        idioms: FlavourIdioms {
            indicator_style: IndicatorStyle::Dot,
            tooltip_style: TooltipStyle::FloatingPillWithBeak,
        },
        palette: FlavourPalettes {
            dark: FlavourPalette {
                surface_tint: Rgba8::rgba(0x1A, 0x1C, 0x22, 0x2E),
                surface_elevated: Some(Rgba8::rgba(0x23, 0x26, 0x2E, 0xE6)),
                surface_solid_fallback: Some(Rgba8::rgba(0x1A, 0x1C, 0x22, 0xF2)),
                hover_fill: Some(Rgba8::rgba(0xFF, 0xFF, 0xFF, 0x18)),
                text_primary: Rgba8::rgb(0xFF, 0xFF, 0xFF),
                text_secondary: Rgba8::rgb(0xC8, 0xCC, 0xD4),
                accent: Rgba8::rgb(0x4D, 0xA3, 0xFF),
                border: Rgba8::rgba(0xFF, 0xFF, 0xFF, 0x38),
                // Protective scrim guarantees WCAG AA >= 4.5:1 even over white wallpapers.
                scrim: Some(Rgba8::rgba(0x10, 0x12, 0x18, 0xCC)),
            },
            light: FlavourPalette {
                surface_tint: Rgba8::rgba(0xF6, 0xF8, 0xFC, 0x38),
                surface_elevated: Some(Rgba8::rgba(0xFF, 0xFF, 0xFF, 0xEB)),
                surface_solid_fallback: Some(Rgba8::rgba(0xF6, 0xF8, 0xFC, 0xF2)),
                hover_fill: Some(Rgba8::rgba(0x00, 0x00, 0x00, 0x10)),
                text_primary: Rgba8::rgb(0x14, 0x16, 0x1A),
                text_secondary: Rgba8::rgb(0x45, 0x4A, 0x54),
                accent: Rgba8::rgb(0x00, 0x66, 0xCC),
                border: Rgba8::rgba(0x00, 0x00, 0x00, 0x1F),
                // Protective scrim guarantees WCAG AA >= 4.5:1 even over black wallpapers.
                scrim: Some(Rgba8::rgba(0xF6, 0xF8, 0xFC, 0xD8)),
            },
        },
    }
}
