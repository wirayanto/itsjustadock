//! Audited `unsafe` + RAII wrappers for Win32, COM, Shell, and WinHTTP APIs
//! (`windows-bindgen` & `windows-rs 0.101`).
//!
//! All `unsafe` blocks in this crate must uphold `AGENTS.md` Section 5
//! invariants (RAII handle cleanup, `// SAFETY:` comments, and FFI panic
//! containment).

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
