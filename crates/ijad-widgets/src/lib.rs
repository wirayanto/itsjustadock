#![forbid(unsafe_code)]
//! Eight built-in desktop widgets, 5-layer sandboxed Luau scripting runtime,
//! hybrid declarative Taffy + safe Direct2D Canvas bridge, frozen `flavour.*`
//! injection, `.d.luau` typings, and per-widget error boundary cards.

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
