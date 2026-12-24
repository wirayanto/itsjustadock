//! Audited `unsafe` + RAII graphics engine: `HostBackdropBrush` + Direct2D,
//! Squircle `CompositionPathGeometry` clip, Direct2D SVG, private WOFF2
//! DirectWrite loader, `GenerationId` device-loss recovery, WARP off-screen
//! backend, and `accesskit_windows`.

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
