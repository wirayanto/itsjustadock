//! Ultra-thin `cdylib` (`ijad_shell_ext.dll`, < 300 KB) implementing Windows 11
//! `IExplorerCommand` + `IEnumExplorerCommand` and forwarding selected paths
//! exclusively over the SDDL-locked Named Pipe IPC endpoint.
//!
//! This crate must never depend on Direct2D, Luau, or WinUI 3 (`AGENTS.md`
//! Section 4).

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
