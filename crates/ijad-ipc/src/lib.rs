#![forbid(unsafe_code)]
//! `protocol_version = 1` JSON messages, 4-byte little-endian length-prefixed
//! framing codec, and transport-agnostic IPC client/server traits.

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
