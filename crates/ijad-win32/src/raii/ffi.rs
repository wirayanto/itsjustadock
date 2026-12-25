//! FFI panic containment helpers (`AGENTS.md` Section 5).
//!
//! Unwinding a Rust panic across a Win32 or COM `extern "system"` callback
//! boundary is undefined behavior. Every callback registered with Windows
//! (`WndProc`, `MonitorEnumProc`, `WinEventProc`, COM vtable entries) must wrap
//! its body in [`catch_ffi_panic`].

use std::panic::{AssertUnwindSafe, catch_unwind};

/// Executes `f` inside [`std::panic::catch_unwind`], returning `fallback` if
/// `f` panics instead of unwinding across a Win32/COM FFI boundary.
pub fn catch_ffi_panic<T, F>(fallback: T, f: F) -> T
where
    F: FnOnce() -> T,
{
    match catch_unwind(AssertUnwindSafe(f)) {
        Ok(value) => value,
        Err(_) => fallback,
    }
}
