#![forbid(unsafe_code)]
//! `ItsJustADock` isolated native WinUI 3 Settings UI binary entrypoint.

fn main() {
    // Phase 0 workspace scaffold (implemented in P4-04).
}

#[cfg(test)]
mod tests {
    #[test]
    fn binary_version_is_defined() {
        assert!(!env!("CARGO_PKG_VERSION").is_empty());
    }
}
