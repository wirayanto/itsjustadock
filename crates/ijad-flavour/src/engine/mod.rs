//! Core Flavour computation engines: 5-layer token cascade, G2 Squircle
//! geometry solver, and automated WCAG 2.1 AA contrast validator.

pub mod cascade;
pub mod squircle;
pub mod wcag;

pub use cascade::{
    HIGH_CONTRAST_BORDER_WIDTH_DIP, REDUCED_MOTION_MAX_DURATION_MS, ThemeResolveInput,
    font_requires_private_loader, resolve_manifest, resolve_theme,
};
pub use squircle::{
    PathCommand, SquirclePath, build_squircle_path, concentric_inner_radius,
    concentric_outer_radius, cubic_bezier_curvature,
};
pub use wcag::{
    ContrastCheckEntry, ContrastCheckKind, WcagAuditReport, audit_manifest_matrix,
    audit_resolved_theme, validate_resolved_theme,
};
