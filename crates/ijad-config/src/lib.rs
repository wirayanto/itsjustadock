#![forbid(unsafe_code)]
//! Portable vs machine-local TOML schemas, `bootstrap.toml` sync root
//! discovery, comment-preserving atomic saves, schema migrations, hash-based
//! anti-reload-loop tracking, and `.ijadprofile` packaging.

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
