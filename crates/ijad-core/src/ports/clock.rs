//! Hexagonal port abstracting UTC wall-clock and monotonic elapsed time for
//! deterministic tests across physics, rate limiting, calendars, and debounce.

use std::sync::Mutex;
use std::time::{Duration, Instant};

use jiff::Timestamp;

/// Hexagonal port abstracting UTC wall-clock and monotonic elapsed time for
/// deterministic tests across physics, rate limiting, calendars, and debounce.
pub trait Clock: Send + Sync {
    /// Returns the current UTC timestamp (`jiff::Timestamp`).
    fn now_utc(&self) -> Timestamp;

    /// Returns monotonically increasing elapsed time since an arbitrary origin.
    fn monotonic(&self) -> Duration;
}

/// Production [`Clock`] backed by the operating system clock.
#[derive(Debug)]
pub struct SystemClock {
    origin: Instant,
}

impl SystemClock {
    /// Creates a new `SystemClock` anchored at the current `Instant`.
    #[must_use]
    pub fn new() -> Self {
        Self {
            origin: Instant::now(),
        }
    }
}

impl Default for SystemClock {
    fn default() -> Self {
        Self::new()
    }
}

impl Clock for SystemClock {
    fn now_utc(&self) -> Timestamp {
        Timestamp::now()
    }

    fn monotonic(&self) -> Duration {
        self.origin.elapsed()
    }
}

/// Deterministic, manually controllable [`Clock`] for unit and integration tests.
#[derive(Debug)]
pub struct FakeClock {
    state: Mutex<FakeClockState>,
}

#[derive(Debug, Clone, Copy)]
struct FakeClockState {
    utc: Timestamp,
    monotonic: Duration,
}

impl FakeClock {
    /// Creates a `FakeClock` starting at `start_utc` with `monotonic = 0`.
    #[must_use]
    pub fn new(start_utc: Timestamp) -> Self {
        Self {
            state: Mutex::new(FakeClockState {
                utc: start_utc,
                monotonic: Duration::ZERO,
            }),
        }
    }

    /// Creates a `FakeClock` anchored at Unix epoch (`1970-01-01T00:00:00Z`).
    #[must_use]
    pub fn unix_epoch() -> Self {
        Self::new(Timestamp::UNIX_EPOCH)
    }

    /// Advances both UTC wall time and monotonic time by `delta`.
    pub fn advance(&self, delta: Duration) {
        let mut guard = self
            .state
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        guard.monotonic = guard.monotonic.saturating_add(delta);
        if let Ok(signed) = jiff::SignedDuration::try_from(delta)
            && let Ok(next_utc) = guard.utc.checked_add(signed)
        {
            guard.utc = next_utc;
        }
    }

    /// Sets the UTC wall-clock timestamp directly without changing monotonic time.
    pub fn set_utc(&self, utc: Timestamp) {
        let mut guard = self
            .state
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        guard.utc = utc;
    }
}

impl Clock for FakeClock {
    fn now_utc(&self) -> Timestamp {
        let guard = self
            .state
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        guard.utc
    }

    fn monotonic(&self) -> Duration {
        let guard = self
            .state
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        guard.monotonic
    }
}
