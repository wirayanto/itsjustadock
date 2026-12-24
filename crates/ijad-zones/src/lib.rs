#![forbid(unsafe_code)]
//! Desktop/Public/Portal virtual model, OneDrive Files On-Demand anti-hydration
//! policy, auto-routing rules engine with manual overrides and catch-all zone,
//! roll-up/quick-hide/marquee/clipboard state machines, and virtual desktop
//! filtering.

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
