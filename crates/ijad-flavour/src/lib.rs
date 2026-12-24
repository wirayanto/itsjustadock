#![forbid(unsafe_code)]
//! Five-layer `ResolvedTheme` cascade, G2 continuous-curvature Squircle Bezier
//! math, 4 built-in presets (`Fluent`, `Glass`, `Adwaita`, `Breeze`), hardened
//! `.ijadflavour` validation, and WCAG AA contrast checks.

/// Semantic crate version reported by the workspace.
pub const CRATE_VERSION: &str = env!("CARGO_PKG_VERSION");

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn crate_version_is_non_empty() {
        assert!(!CRATE_VERSION.is_empty());
    }
}
