#![forbid(unsafe_code)]
//! Multi-HIG Desktop Flavour Engine for `ItsJustADock` (Layer 2 Application Service).
//!
//! ## Clean Architecture Modules
//!
//! - [`error`] — Typed flavour parsing, validation, and WCAG audit errors.
//! - [`model`] — Declarative `flavour.toml` manifest schema, sparse Layer 3/4
//!   [`ThemeOverrides`], and immutable [`ResolvedTheme`] (`Arc<ResolvedTheme>`).
//! - [`presets`] — Official trademark-safe built-in presets (`Fluent`, `Glass`,
//!   `Adwaita`, `Breeze`), Layer 0 compiled defaults, and [`FlavourRegistry`].
//! - [`engine`] — Five-layer token cascade resolver, pure-Rust G2 continuous-curvature
//!   Squircle cubic Bezier solver, and automated WCAG 2.1 AA (`>= 4.5:1`) validator.
//! - [`parser`] — Safe `flavour.toml` parser with size bounds, slug validation,
//!   and numeric range clamping.
//!
//! This crate is strictly `#![forbid(unsafe_code)]` and compiles/tests
//! deterministically on both Linux and Windows (`x64` & `ARM64`).

pub mod engine;
pub mod error;
pub mod model;
pub mod parser;
pub mod presets;

pub use engine::{
    ContrastCheckEntry, ContrastCheckKind, HIGH_CONTRAST_BORDER_WIDTH_DIP, PathCommand,
    REDUCED_MOTION_MAX_DURATION_MS, SquirclePath, ThemeResolveInput, WcagAuditReport,
    audit_manifest_matrix, audit_resolved_theme, build_squircle_path, concentric_inner_radius,
    concentric_outer_radius, cubic_bezier_curvature, font_requires_private_loader,
    resolve_manifest, resolve_theme, validate_resolved_theme,
};
pub use error::{FlavourError, FlavourResult};
pub use model::{
    FLAVOUR_SCHEMA_VERSION, FlavourGeometry, FlavourIdioms, FlavourManifest, FlavourMaterial,
    FlavourMotion, FlavourPalette, FlavourPalettes, FlavourTypography, IconSetKind, IndicatorStyle,
    MAX_BLUR_RADIUS_DIP, MAX_BORDER_WIDTH_DIP, MAX_CORNER_RADIUS_DIP, MAX_FLOATING_GAP_DIP,
    MAX_FONT_SIZE_DIP, MAX_ICON_STROKE_WIDTH, MAX_MAGNIFICATION_SCALE, MAX_NOISE_OPACITY,
    MAX_SATURATION, MIN_BORDER_WIDTH_DIP, MIN_FONT_SIZE_DIP, MIN_ICON_STROKE_WIDTH,
    MIN_MAGNIFICATION_SCALE, MIN_SATURATION, MotionKind, ResolvedAccessibility, ResolvedGeometry,
    ResolvedMaterial, ResolvedMotion, ResolvedPalette, ResolvedTheme, ResolvedTypography,
    ThemeOverrides, TooltipStyle, clamp_finite,
};
pub use parser::{
    MAX_FLAVOUR_NAME_CHARS, MAX_FLAVOUR_TOML_BYTES, parse_flavour_toml, serialize_flavour_toml,
    validate_manifest,
};
pub use presets::{
    FlavourRegistry, adwaita_manifest, all_builtin_manifests, breeze_manifest, builtin_manifest,
    engine_default_manifest, fluent_manifest, glass_manifest,
};

/// Semantic crate version reported by the workspace.
pub const CRATE_VERSION: &str = env!("CARGO_PKG_VERSION");
