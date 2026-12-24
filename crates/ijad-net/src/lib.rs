#![forbid(unsafe_code)]
//! Host-Mediated HTTPS policy engine (domain allowlist, rate limiter, disk
//! cache, fullscreen auto-pause), RSS/Atom parser, `.ics` calendar/holiday
//! parser, and Open-Meteo adapter.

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
