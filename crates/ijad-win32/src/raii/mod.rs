//! RAII handle wrappers and FFI panic containment primitives.

pub mod ffi;
pub mod handle;

pub use ffi::catch_ffi_panic;
pub use handle::WaitOutcome;
#[cfg(windows)]
pub use handle::{
    BorrowedIcon, HiddenMessageWindow, OwnedEvent, OwnedHandle, OwnedIcon, OwnedLocalMem,
    current_process_handle_count,
};
