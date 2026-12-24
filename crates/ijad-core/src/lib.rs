#![forbid(unsafe_code)]
//! Core domain models, hexagonal traits, spring physics, magnification math,
//! magnetic snap solver, EDID topology fingerprints, and WCAG luminance math.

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
