//! Audited `unsafe` + RAII reference-counted Pub-Sub sensor bus: user-mode
//! CPU/RAM/Disk/Net/GPU/NPU collectors, WinRT SMTC, WASAPI Loopback + `rustfft`
//! with `-70 dBFS` silence sleep, and optional read-only HWiNFO Shared Memory.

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
