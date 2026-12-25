//! Thread-safe BLAKE3 write-hash registry preventing hot-reload feedback loops
//! (`TECHNICAL_DESIGN.md` Section 7.3).
//!
//! Before atomically replacing a TOML file, `ConfigStore` records the BLAKE3
//! digest of the exact bytes being written. When the filesystem watcher later
//! fires for that file, it hashes the on-disk bytes and skips reloading when
//! the digest matches the last self-write.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use crate::schema::bootstrap::normalize_for_compare;

/// Shared BLAKE3 digest table tracking the most recent bytes written by this
/// process for each configuration file path.
#[derive(Debug, Clone, Default)]
pub struct WriteHashTracker {
    hashes: Arc<Mutex<HashMap<PathBuf, blake3::Hash>>>,
}

impl WriteHashTracker {
    /// Creates an empty tracker.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Computes the BLAKE3 hash of raw file bytes.
    #[must_use]
    pub fn compute_hash(bytes: &[u8]) -> blake3::Hash {
        blake3::hash(bytes)
    }

    /// Records the BLAKE3 digest of `bytes` written to `path` and returns the hash.
    pub fn record_write(&self, path: &Path, bytes: &[u8]) -> blake3::Hash {
        let digest = Self::compute_hash(bytes);
        self.record_hash(path, digest);
        digest
    }

    /// Records an already-computed BLAKE3 digest for `path`.
    pub fn record_hash(&self, path: &Path, hash: blake3::Hash) {
        let key = normalize_for_compare(path);
        let mut guard = self
            .hashes
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        guard.insert(key, hash);
    }

    /// Returns `true` if `bytes` matches the last self-written digest for `path`.
    #[must_use]
    pub fn is_self_write(&self, path: &Path, bytes: &[u8]) -> bool {
        let digest = Self::compute_hash(bytes);
        self.is_self_write_hash(path, digest)
    }

    /// Returns `true` if `hash` matches the last self-written digest for `path`.
    #[must_use]
    pub fn is_self_write_hash(&self, path: &Path, hash: blake3::Hash) -> bool {
        let key = normalize_for_compare(path);
        let guard = self
            .hashes
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        guard.get(&key).is_some_and(|recorded| *recorded == hash)
    }

    /// Returns the last recorded digest for `path`, if any.
    #[must_use]
    pub fn last_hash(&self, path: &Path) -> Option<blake3::Hash> {
        let key = normalize_for_compare(path);
        let guard = self
            .hashes
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        guard.get(&key).copied()
    }

    /// Removes the tracked digest for `path`.
    pub fn forget(&self, path: &Path) {
        let key = normalize_for_compare(path);
        let mut guard = self
            .hashes
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        guard.remove(&key);
    }

    /// Clears all tracked write hashes.
    pub fn clear(&self) {
        let mut guard = self
            .hashes
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        guard.clear();
    }
}
