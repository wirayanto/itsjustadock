//! Accessibility tree builder (`accesskit 0.25`) and Windows UI Automation
//! base adapter (`accesskit_windows 0.35`).

mod tree;
#[cfg(windows)]
mod windows;

pub use tree::{
    A11yActionQueue, A11yNodeSpec, A11yTreeSnapshot, ROOT_NODE_ID, SharedA11yState,
    dip_rect_to_a11y_rect,
};
#[cfg(windows)]
pub use windows::{PendingGetObjectResponse, Win32A11yAdapter};
