//! Declarative flavour manifests, sparse user/module overrides, and immutable
//! [`ResolvedTheme`] snapshots.

pub mod hex_color;
pub mod manifest;
pub mod overrides;
pub mod resolved;

pub use manifest::{
    FLAVOUR_SCHEMA_VERSION, FlavourGeometry, FlavourIdioms, FlavourManifest, FlavourMaterial,
    FlavourMotion, FlavourPalette, FlavourPalettes, FlavourTypography, IconSetKind, IndicatorStyle,
    MAX_BLUR_RADIUS_DIP, MAX_BORDER_WIDTH_DIP, MAX_CORNER_RADIUS_DIP, MAX_FLOATING_GAP_DIP,
    MAX_FONT_SIZE_DIP, MAX_ICON_STROKE_WIDTH, MAX_MAGNIFICATION_SCALE, MAX_NOISE_OPACITY,
    MAX_SATURATION, MIN_BORDER_WIDTH_DIP, MIN_FONT_SIZE_DIP, MIN_ICON_STROKE_WIDTH,
    MIN_MAGNIFICATION_SCALE, MIN_SATURATION, MotionKind, TooltipStyle, clamp_finite,
};
pub use overrides::ThemeOverrides;
pub use resolved::{
    ResolvedAccessibility, ResolvedGeometry, ResolvedMaterial, ResolvedMotion, ResolvedPalette,
    ResolvedTheme, ResolvedTypography,
};
