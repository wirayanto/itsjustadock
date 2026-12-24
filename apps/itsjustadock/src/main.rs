#![forbid(unsafe_code)]
//! `ItsJustADock` Core Runner binary entrypoint.

fn main() {
    // Phase 0 workspace scaffold (implemented in P0-09).
}

#[cfg(test)]
mod tests {
    #[test]
    fn binary_version_is_defined() {
        assert!(!env!("CARGO_PKG_VERSION").is_empty());
    }
}
