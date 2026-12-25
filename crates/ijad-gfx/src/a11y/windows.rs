//! Windows UI Automation (`accesskit_windows 0.35`) base adapter integrated
//! directly into `OverlayWindow`'s `WM_GETOBJECT` and focus message flow.

#![cfg(windows)]

use core::ffi::c_void;

use accesskit::ActionRequest;
use accesskit_windows::{Adapter, HWND, LPARAM, LRESULT, QueuedEvents, WPARAM};
use ijad_core::DpiScale;

use crate::a11y::tree::{A11yActionQueue, A11yTreeSnapshot, SharedA11yState};

/// Deferred UI Automation `WM_GETOBJECT` response that MUST be converted to
/// `isize` **after** dropping any `RefCell` / mutex borrows on window state
/// (prevents nested `WM_GETOBJECT` re-entrancy borrow panics).
pub struct PendingGetObjectResponse {
    inner: Box<dyn FnOnce() -> LRESULT>,
}

impl PendingGetObjectResponse {
    /// Executes `UiaReturnRawElementProvider` and returns the raw Win32 `LRESULT`.
    #[must_use]
    pub fn into_lresult(self) -> isize {
        (self.inner)().0
    }
}

/// Base Windows UI Automation adapter owned by an overlay window.
pub struct Win32A11yAdapter {
    adapter: Adapter,
    state: SharedA11yState,
    actions: A11yActionQueue,
}

impl Win32A11yAdapter {
    /// Initializes UI Automation and binds an [`accesskit_windows::Adapter`] to
    /// a hidden `hwnd`.
    ///
    /// Must be called **before** the window receives its first `WM_GETOBJECT`
    /// or is shown on screen.
    #[must_use]
    pub fn new(hwnd: *mut c_void, initial_tree: A11yTreeSnapshot, dpi: DpiScale) -> Self {
        let actions = A11yActionQueue::new();
        let state = SharedA11yState::new(initial_tree, dpi);
        let adapter = Adapter::new(HWND(hwnd), false, actions.clone());
        Self {
            adapter,
            state,
            actions,
        }
    }

    /// Handles `WM_GETOBJECT` lazily. Returns a [`PendingGetObjectResponse`]
    /// whose [`PendingGetObjectResponse::into_lresult`] MUST be invoked after
    /// releasing any active borrow on the adapter or window state.
    pub fn prepare_wm_getobject(
        &mut self,
        wparam: usize,
        lparam: isize,
    ) -> Option<PendingGetObjectResponse> {
        let response =
            self.adapter
                .handle_wm_getobject(WPARAM(wparam), LPARAM(lparam), &mut self.state)?;
        Some(PendingGetObjectResponse {
            inner: Box::new(move || response.into()),
        })
    }

    /// Updates the accessibility tree snapshot and returns any queued UIA events
    /// to be raised outside of window-state locks.
    pub fn update_tree(
        &mut self,
        snapshot: A11yTreeSnapshot,
        dpi: DpiScale,
    ) -> Option<QueuedEvents> {
        self.state.update(snapshot.clone(), dpi);
        self.adapter
            .update_if_active(move || snapshot.to_tree_update(dpi))
    }

    /// Updates the stored DPI scale for subsequent tree serializations.
    pub fn set_dpi(&mut self, dpi: DpiScale) {
        self.state.set_dpi(dpi);
    }

    /// Updates window focus state and returns any queued UIA focus events.
    pub fn update_focus(&mut self, is_focused: bool) -> Option<QueuedEvents> {
        self.adapter.update_window_focus_state(is_focused)
    }

    /// Drains incoming assistive-technology [`ActionRequest`]s in FIFO order.
    #[must_use]
    pub fn drain_actions(&self) -> Vec<ActionRequest> {
        self.actions.drain()
    }
}
