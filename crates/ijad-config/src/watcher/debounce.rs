//! Pure, deterministic per-path event debouncer used by [`super::ConfigWatcher`].
//!
//! Coalesces burst filesystem events (e.g., OneDrive sync, `git pull`, or
//! multi-step editor saves) within a configurable quiet window (`120 ms`
//! default per `TECHNICAL_DESIGN.md` Section 7.3) without sleeping in unit tests.

use std::collections::HashMap;
use std::path::PathBuf;
use std::time::{Duration, Instant};

/// Default configuration hot-reload debounce window (`120 ms`).
pub const DEFAULT_DEBOUNCE_MS: u64 = 120;

/// Deterministic per-path trailing-edge debouncer.
#[derive(Debug)]
pub struct DebounceEngine {
    window: Duration,
    pending: HashMap<PathBuf, Instant>,
}

impl DebounceEngine {
    /// Creates a debouncer with the given quiet window duration.
    #[must_use]
    pub fn new(window: Duration) -> Self {
        Self {
            window,
            pending: HashMap::new(),
        }
    }

    /// Creates a debouncer configured with [`DEFAULT_DEBOUNCE_MS`] (`120 ms`).
    #[must_use]
    pub fn with_default_window() -> Self {
        Self::new(Duration::from_millis(DEFAULT_DEBOUNCE_MS))
    }

    /// Records (or refreshes) an event for `path` at timestamp `now`.
    pub fn record(&mut self, path: PathBuf, now: Instant) {
        self.pending.insert(path, now);
    }

    /// Returns `true` when no debounced paths are queued.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.pending.is_empty()
    }

    /// Returns the duration until the earliest pending path becomes ready, or
    /// `None` if no events are pending.
    #[must_use]
    pub fn time_until_next_ready(&self, now: Instant) -> Option<Duration> {
        let mut earliest_deadline: Option<Instant> = None;
        for &last_seen in self.pending.values() {
            let deadline = last_seen + self.window;
            earliest_deadline = Some(match earliest_deadline {
                Some(current) => current.min(deadline),
                None => deadline,
            });
        }
        earliest_deadline.map(|deadline| deadline.saturating_duration_since(now))
    }

    /// Drains and returns all paths whose trailing quiet window has elapsed at `now`,
    /// sorted deterministically for reproducible processing order.
    #[must_use]
    pub fn drain_ready(&mut self, now: Instant) -> Vec<PathBuf> {
        let mut ready = Vec::new();
        self.pending.retain(|path, last_seen| {
            if now.saturating_duration_since(*last_seen) >= self.window {
                ready.push(path.clone());
                false
            } else {
                true
            }
        });
        ready.sort();
        ready
    }
}
