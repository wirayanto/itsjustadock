//! Deterministic 60 Hz [`PreviewPatch`] throttler (`docs/TECHNICAL_DESIGN.md` §8,
//! `docs/RESEARCH.md` §72).
//!
//! Coalesces rapid Settings UI slider drags so at most 60 live-preview patches
//! per second cross the Named Pipe while always preserving the latest value.

use std::time::Duration;

use ijad_core::Clock;

use crate::protocol::preview::PreviewPatch;

/// Maximum live-preview streaming cadence specified for Settings UI (`60 Hz`).
pub const DEFAULT_PREVIEW_MAX_HZ: u32 = 60;

/// Minimum interval between emitted `PreviewPatch` frames at `60 Hz` (`16.666 ms`).
pub const DEFAULT_PREVIEW_MIN_INTERVAL: Duration =
    Duration::from_nanos(1_000_000_000 / DEFAULT_PREVIEW_MAX_HZ as u64);

/// Pure deterministic latest-value coalescing throttler for [`PreviewPatch`] streams.
#[derive(Debug, Clone)]
pub struct PreviewPatchThrottler {
    min_interval: Duration,
    last_emit: Option<Duration>,
    pending: Option<PreviewPatch>,
}

impl Default for PreviewPatchThrottler {
    fn default() -> Self {
        Self::new()
    }
}

impl PreviewPatchThrottler {
    /// Creates a throttler capped at `60 Hz` ([`DEFAULT_PREVIEW_MIN_INTERVAL`]).
    #[must_use]
    pub const fn new() -> Self {
        Self {
            min_interval: DEFAULT_PREVIEW_MIN_INTERVAL,
            last_emit: None,
            pending: None,
        }
    }

    /// Creates a throttler with a custom minimum emission interval.
    #[must_use]
    pub const fn with_min_interval(min_interval: Duration) -> Self {
        Self {
            min_interval,
            last_emit: None,
            pending: None,
        }
    }

    /// Returns the configured minimum interval between emitted patches.
    #[must_use]
    pub const fn min_interval(&self) -> Duration {
        self.min_interval
    }

    /// Submits a new [`PreviewPatch`] using `clock` for monotonic pacing.
    ///
    /// - Emits immediately if no patch has been sent yet or `min_interval` has elapsed.
    /// - Otherwise stores `patch` as the single latest pending value (discarding
    ///   any older unsent patch) and returns `None`.
    pub fn submit(&mut self, patch: PreviewPatch, clock: &dyn Clock) -> Option<PreviewPatch> {
        let now = clock.monotonic();
        if self.can_emit_at(now) {
            self.last_emit = Some(now);
            self.pending = None;
            Some(patch)
        } else {
            self.pending = Some(patch);
            None
        }
    }

    /// Emits the coalesced pending patch if `min_interval` has now elapsed.
    pub fn poll_due(&mut self, clock: &dyn Clock) -> Option<PreviewPatch> {
        let now = clock.monotonic();
        if self.pending.is_some() && self.can_emit_at(now) {
            self.last_emit = Some(now);
            self.pending.take()
        } else {
            None
        }
    }

    /// Immediately flushes any trailing pending patch regardless of remaining
    /// throttle interval (e.g., on pointer release before debounced TOML save).
    pub fn flush(&mut self, clock: &dyn Clock) -> Option<PreviewPatch> {
        let patch = self.pending.take()?;
        self.last_emit = Some(clock.monotonic());
        Some(patch)
    }

    /// Returns `true` if a coalesced patch is waiting to be emitted.
    #[must_use]
    pub const fn has_pending(&self) -> bool {
        self.pending.is_some()
    }

    /// Discards any pending patch and resets throttle timing.
    pub fn reset(&mut self) {
        self.last_emit = None;
        self.pending = None;
    }

    fn can_emit_at(&self, now: Duration) -> bool {
        match self.last_emit {
            None => true,
            Some(last) => now.saturating_sub(last) >= self.min_interval,
        }
    }
}
