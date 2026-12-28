//! Audited `unsafe` + RAII dual-layer `WS_EX_NOREDIRECTIONBITMAP` overlay HWND
//! (`TECHNICAL_DESIGN.md` Section 4.2, `AGENTS.md` Hard Never-Do #5).
//!
//! - Uses `WS_EX_NOREDIRECTIONBITMAP | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE`.
//! - Applies `DWMWA_USE_HOSTBACKDROPBRUSH` (`17`) — never `DWMWA_SYSTEMBACKDROP_TYPE`
//!   or undocumented `SetWindowCompositionAttribute`.
//! - Integrates `WM_NCHITTEST` partial click-through (`HTTRANSPARENT`), `WM_DPICHANGED`,
//!   `WM_WINDOWPOSCHANGING` (`SWP_NOZORDER` anchor for `HWND_BOTTOM`), and
//!   `accesskit_windows` `WM_GETOBJECT` with panic containment (`catch_ffi_panic`).

#![cfg(windows)]

use core::cell::RefCell;
use core::ffi::c_void;
use core::mem::size_of;
use std::rc::Rc;

use accesskit::ActionRequest;
use ijad_core::{DpiScale, RectPx, WindowId, WindowZOrder};
use ijad_win32::catch_ffi_panic;
use windows_window::Window;

use crate::a11y::{A11yTreeSnapshot, Win32A11yAdapter};
use crate::bindings::{
    BOOL, DWMWA_USE_HOSTBACKDROPBRUSH, DwmFlush, DwmSetWindowAttribute, GWL_EXSTYLE, GetClientRect,
    GetDpiForWindow, GetWindowLongW, HTCLIENT, HTTRANSPARENT, HWND, HWND_BOTTOM, HWND_NOTOPMOST,
    HWND_TOPMOST, POINT, RECT, SW_HIDE, SW_SHOWNOACTIVATE, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE,
    SWP_NOZORDER, ScreenToClient, SetWindowLongW, SetWindowPos, ShowWindow, WINDOWPOS,
    WM_DPICHANGED, WM_GETOBJECT, WM_KILLFOCUS, WM_NCHITTEST, WM_SETFOCUS, WM_WINDOWPOSCHANGING,
    WS_EX_TRANSPARENT,
};
use crate::d2d::{DualLayerComposition, PresentOutcome};
use crate::device::GfxContext;
use crate::error::{GfxError, GfxResult};
use crate::scene::{BackdropMaterialSpec, RenderScene};
use crate::window::config::{HitTestDecision, HitTestPolicy, OverlayWindowConfig};

/// Shared per-window UI-thread state accessed from the `windows-window` message
/// handler and [`OverlayWindow`] methods.
struct OverlaySharedState {
    dpi: DpiScale,
    hit_test: HitTestPolicy,
    lock_bottom_z_order: bool,
    a11y: Option<Win32A11yAdapter>,
}

/// RAII `WS_EX_NOREDIRECTIONBITMAP` top-level overlay `HWND` shell.
///
/// Dropping [`OverlayWindow`] destroys the underlying native window via
/// `windows_window::Window`'s `Drop` implementation.
pub struct OverlayWindow {
    window: Window,
    shared: Rc<RefCell<OverlaySharedState>>,
    host_backdrop_attribute_hr: Option<i32>,
}

impl OverlayWindow {
    /// Creates a new `WS_EX_NOREDIRECTIONBITMAP` overlay window on the calling
    /// STA UI thread, applies `DWMWA_USE_HOSTBACKDROPBRUSH`, initializes
    /// `accesskit_windows` while hidden, positions the window, and shows it
    /// via `SW_SHOWNOACTIVATE` only if `config.visible` is `true`.
    pub fn create(config: &OverlayWindowConfig) -> GfxResult<Self> {
        let styles = config.compute_styles();
        let initial_w = config.bounds_px.width().max(1);
        let initial_h = config.bounds_px.height().max(1);

        let shared = Rc::new(RefCell::new(OverlaySharedState {
            dpi: DpiScale::STANDARD,
            hit_test: HitTestPolicy {
                click_through: config.click_through,
                regions_dip: Vec::new(),
            },
            lock_bottom_z_order: matches!(config.z_order, WindowZOrder::Bottom),
            a11y: None,
        }));

        let msg_shared = Rc::clone(&shared);
        let window = Window::new(&config.title)
            .style(styles.style)
            .ex_style(styles.ex_style)
            .size(initial_w, initial_h)
            .visible(false)
            .quit_on_close(false)
            .on_message(move |raw_hwnd, msg, wparam, lparam| {
                catch_ffi_panic(None, || {
                    handle_overlay_message(&msg_shared, raw_hwnd, msg, wparam, lparam)
                })
            })
            .create()
            .map_err(|err| GfxError::Window {
                api: "windows_window::WindowBuilder::create",
                detail: err.to_string(),
            })?;

        let raw_hwnd = window.hwnd();
        if raw_hwnd.is_null() {
            return Err(GfxError::Window {
                api: "Window::hwnd",
                detail: "created overlay window returned null HWND".to_owned(),
            });
        }
        let hwnd = raw_hwnd.cast::<crate::bindings::HWND__>();

        // Query initial PerMonitorV2 DPI for this HWND.
        // SAFETY: `hwnd` is a live window owned by `window` on this thread.
        let dpi_raw = unsafe { GetDpiForWindow(hwnd) };
        let dpi = DpiScale::from_dpi(dpi_raw);

        // Apply DWMWA_USE_HOSTBACKDROPBRUSH (17) — never DWMWA_SYSTEMBACKDROP_TYPE.
        let host_backdrop_attribute_hr = if config.enable_host_backdrop_attribute {
            let enabled: BOOL = 1;
            // SAFETY: `hwnd` is a valid top-level HWND and `enabled` is a 4-byte `BOOL`
            // matching `DWMWA_USE_HOSTBACKDROPBRUSH` (`17`).
            let hr = unsafe {
                DwmSetWindowAttribute(
                    hwnd,
                    DWMWA_USE_HOSTBACKDROPBRUSH as u32,
                    core::ptr::addr_of!(enabled).cast::<c_void>(),
                    size_of::<BOOL>() as u32,
                )
            };
            Some(hr)
        } else {
            None
        };

        // Initialize AccessKit Windows UI Automation adapter BEFORE showing the window.
        let initial_bounds_dip = dpi.rect_px_to_dip(RectPx::from_xywh(0, 0, initial_w, initial_h));
        let initial_tree = A11yTreeSnapshot::single_window(&config.title, initial_bounds_dip);
        let a11y = Win32A11yAdapter::new(raw_hwnd, initial_tree, dpi);
        {
            let mut state = shared.borrow_mut();
            state.dpi = dpi;
            state.a11y = Some(a11y);
        }

        let overlay = Self {
            window,
            shared,
            host_backdrop_attribute_hr,
        };

        overlay.set_bounds_and_z_order(config.bounds_px, config.z_order)?;
        if config.visible {
            overlay.set_visible(true);
        }

        Ok(overlay)
    }

    /// Returns the raw native `HWND` pointer.
    #[must_use]
    pub fn hwnd(&self) -> *mut c_void {
        self.window.hwnd()
    }

    /// Returns the opaque cross-platform [`WindowId`].
    #[must_use]
    pub fn window_id(&self) -> WindowId {
        WindowId(self.window.hwnd() as usize as u64)
    }

    /// Returns the current [`DpiScale`] tracked for this overlay window.
    #[must_use]
    pub fn dpi(&self) -> DpiScale {
        self.shared.borrow().dpi
    }

    /// Returns the raw `HRESULT` returned by `DwmSetWindowAttribute(DWMWA_USE_HOSTBACKDROPBRUSH)`
    /// (`Some(0)` when applied cleanly on Windows 11 desktop composition).
    #[must_use]
    pub const fn host_backdrop_attribute_hresult(&self) -> Option<i32> {
        self.host_backdrop_attribute_hr
    }

    /// Returns `true` if `DWMWA_USE_HOSTBACKDROPBRUSH` returned `S_OK`.
    #[must_use]
    pub const fn host_backdrop_attribute_applied(&self) -> bool {
        matches!(self.host_backdrop_attribute_hr, Some(0))
    }

    /// Returns the live Win32 `GWL_EXSTYLE` bitmask queried directly from the OS.
    #[must_use]
    pub fn extended_style_bits(&self) -> u32 {
        let hwnd = self.raw_hwnd();
        if hwnd.is_null() {
            return 0;
        }
        // SAFETY: `hwnd` is a live window owned by `self`.
        unsafe { GetWindowLongW(hwnd, GWL_EXSTYLE) as u32 }
    }

    /// Returns the current client area `(width_px, height_px)`.
    #[must_use]
    pub fn client_size_px(&self) -> (u32, u32) {
        let hwnd = self.raw_hwnd();
        if hwnd.is_null() {
            return (0, 0);
        }
        let mut rect = RECT::default();
        // SAFETY: `hwnd` is a valid window handle and `rect` is a valid writable `RECT`.
        let ok = unsafe { GetClientRect(hwnd, &mut rect) };
        if ok == 0 {
            return (0, 0);
        }
        let w = (rect.right - rect.left).max(0) as u32;
        let h = (rect.bottom - rect.top).max(0) as u32;
        (w, h)
    }

    /// Updates physical window bounds without activating the window.
    pub fn set_bounds(&self, bounds: RectPx) -> GfxResult<()> {
        let hwnd = self.raw_hwnd();
        if hwnd.is_null() {
            return Err(GfxError::Window {
                api: "SetWindowPos",
                detail: "overlay HWND has already been destroyed".to_owned(),
            });
        }
        // SAFETY: `hwnd` is a live top-level window owned by `self`.
        let ok = unsafe {
            SetWindowPos(
                hwnd,
                core::ptr::null_mut(),
                bounds.left,
                bounds.top,
                bounds.width().max(1),
                bounds.height().max(1),
                (SWP_NOACTIVATE | SWP_NOZORDER) as u32,
            )
        };
        if ok == 0 {
            return Err(GfxError::Window {
                api: "SetWindowPos",
                detail: "failed to update overlay window bounds".to_owned(),
            });
        }
        Ok(())
    }

    /// Updates both physical bounds and Z-order (`Topmost`, `Bottom`, or `Above`)
    /// without activating the window.
    pub fn set_bounds_and_z_order(&self, bounds: RectPx, z_order: WindowZOrder) -> GfxResult<()> {
        let hwnd = self.raw_hwnd();
        if hwnd.is_null() {
            return Err(GfxError::Window {
                api: "SetWindowPos",
                detail: "overlay HWND has already been destroyed".to_owned(),
            });
        }

        // Temporarily unlock `WM_WINDOWPOSCHANGING` bottom lock while applying explicit Z-order.
        let desired_bottom = matches!(z_order, WindowZOrder::Bottom);
        self.shared.borrow_mut().lock_bottom_z_order = false;

        let insert_after = z_order_to_hwnd(z_order);
        // SAFETY: `hwnd` is a live top-level window owned by `self`; `insert_after`
        // is a valid Win32 Z-order sentinel or caller-supplied target `HWND`.
        let ok = unsafe {
            SetWindowPos(
                hwnd,
                insert_after,
                bounds.left,
                bounds.top,
                bounds.width().max(1),
                bounds.height().max(1),
                SWP_NOACTIVATE as u32,
            )
        };
        self.shared.borrow_mut().lock_bottom_z_order = desired_bottom;

        if ok == 0 {
            return Err(GfxError::Window {
                api: "SetWindowPos",
                detail: "failed to set overlay window bounds and Z-order".to_owned(),
            });
        }
        Ok(())
    }

    /// Updates only window Z-order without moving, resizing, or activating.
    pub fn set_z_order(&self, z_order: WindowZOrder) -> GfxResult<()> {
        let hwnd = self.raw_hwnd();
        if hwnd.is_null() {
            return Err(GfxError::Window {
                api: "SetWindowPos",
                detail: "overlay HWND has already been destroyed".to_owned(),
            });
        }

        let desired_bottom = matches!(z_order, WindowZOrder::Bottom);
        self.shared.borrow_mut().lock_bottom_z_order = false;

        let insert_after = z_order_to_hwnd(z_order);
        // SAFETY: `hwnd` is a live top-level window owned by `self`.
        let ok = unsafe {
            SetWindowPos(
                hwnd,
                insert_after,
                0,
                0,
                0,
                0,
                (SWP_NOACTIVATE | SWP_NOMOVE | SWP_NOSIZE) as u32,
            )
        };
        self.shared.borrow_mut().lock_bottom_z_order = desired_bottom;

        if ok == 0 {
            return Err(GfxError::Window {
                api: "SetWindowPos",
                detail: "failed to update overlay Z-order".to_owned(),
            });
        }
        Ok(())
    }

    /// Shows (`SW_SHOWNOACTIVATE`) or hides (`SW_HIDE`) the overlay window
    /// without stealing foreground focus.
    pub fn set_visible(&self, visible: bool) {
        let hwnd = self.raw_hwnd();
        if hwnd.is_null() {
            return;
        }
        let cmd = if visible { SW_SHOWNOACTIVATE } else { SW_HIDE };
        // SAFETY: `hwnd` is a live top-level window owned by `self`.
        unsafe {
            let _ = ShowWindow(hwnd, cmd);
        }
    }

    /// Updates the `WM_NCHITTEST` interactive hit-region / partial click-through policy.
    pub fn set_hit_test_policy(&self, policy: HitTestPolicy) {
        let click_through = policy.click_through;
        self.shared.borrow_mut().hit_test = policy;
        self.apply_click_through_ex_style(click_through);
    }

    /// Toggles full click-through (`WS_EX_TRANSPARENT`).
    pub fn set_click_through(&self, enabled: bool) {
        self.shared.borrow_mut().hit_test.click_through = enabled;
        self.apply_click_through_ex_style(enabled);
    }

    /// Updates the AccessKit UI Automation accessibility tree snapshot and raises
    /// any queued UIA notifications outside of window-state locks.
    pub fn update_a11y_tree(&self, snapshot: A11yTreeSnapshot) {
        let queued = {
            let mut state = self.shared.borrow_mut();
            let dpi = state.dpi;
            state
                .a11y
                .as_mut()
                .and_then(|adapter| adapter.update_tree(snapshot, dpi))
        };
        if let Some(events) = queued {
            events.raise();
        }
    }

    /// Drains any queued assistive-technology [`ActionRequest`]s for this window.
    #[must_use]
    pub fn drain_a11y_actions(&self) -> Vec<ActionRequest> {
        let state = self.shared.borrow();
        state
            .a11y
            .as_ref()
            .map(Win32A11yAdapter::drain_actions)
            .unwrap_or_default()
    }

    fn apply_click_through_ex_style(&self, enabled: bool) {
        let hwnd = self.raw_hwnd();
        if hwnd.is_null() {
            return;
        }
        // SAFETY: `hwnd` is a live top-level window owned by `self`; updating
        // `GWL_EXSTYLE` toggles `WS_EX_TRANSPARENT` cleanly.
        unsafe {
            let current = GetWindowLongW(hwnd, GWL_EXSTYLE);
            let next = if enabled {
                current | WS_EX_TRANSPARENT
            } else {
                current & !WS_EX_TRANSPARENT
            };
            if next != current {
                let _ = SetWindowLongW(hwnd, GWL_EXSTYLE, next);
            }
        }
    }

    fn raw_hwnd(&self) -> HWND {
        self.window.hwnd().cast::<crate::bindings::HWND__>()
    }
}

/// Safe RAII owner pairing a `WS_EX_NOREDIRECTIONBITMAP` [`OverlayWindow`] with
/// its attached [`DualLayerComposition`] visual tree.
///
/// Field declaration order guarantees `composition` is always dropped strictly
/// before `window` destroys the underlying `HWND`, satisfying
/// [`DualLayerComposition::attach_to_hwnd`]'s lifetime safety contract so Layer 3
/// and Layer 5 callers never require `unsafe`.
pub struct ComposedOverlayWindow {
    composition: DualLayerComposition,
    window: OverlayWindow,
}

impl ComposedOverlayWindow {
    /// Creates an [`OverlayWindow`] and attaches a [`DualLayerComposition`] visual
    /// tree on the calling STA UI thread (which must own a live
    /// [`crate::CompositionDispatcher`]).
    pub fn create(
        config: &OverlayWindowConfig,
        ctx: &mut GfxContext,
        material: BackdropMaterialSpec,
    ) -> GfxResult<Self> {
        let mut hidden_config = config.clone();
        hidden_config.visible = false;

        let window = OverlayWindow::create(&hidden_config)?;
        let (raw_w, raw_h) = window.client_size_px();
        let width_px = raw_w.max(config.bounds_px.width().max(1) as u32);
        let height_px = raw_h.max(config.bounds_px.height().max(1) as u32);
        let dpi = window.dpi();
        let is_topmost = matches!(config.z_order, WindowZOrder::Topmost);

        // SAFETY: `window` is a valid top-level `WS_EX_NOREDIRECTIONBITMAP` HWND
        // owned by this STA thread; `Self` declares `composition` before `window`
        // so `DualLayerComposition` is guaranteed to drop strictly before `window`.
        let composition = unsafe {
            DualLayerComposition::attach_to_hwnd(
                window.hwnd(),
                ctx,
                width_px,
                height_px,
                dpi,
                is_topmost,
                material,
            )?
        };

        if config.visible {
            window.set_visible(true);
        }

        Ok(Self {
            composition,
            window,
        })
    }

    /// Returns a reference to the underlying [`OverlayWindow`].
    #[must_use]
    pub const fn window(&self) -> &OverlayWindow {
        &self.window
    }

    /// Returns a reference to the attached [`DualLayerComposition`].
    #[must_use]
    pub const fn composition(&self) -> &DualLayerComposition {
        &self.composition
    }

    /// Returns mutable access to the attached [`DualLayerComposition`].
    pub fn composition_mut(&mut self) -> &mut DualLayerComposition {
        &mut self.composition
    }

    /// Updates Layer-A backdrop material and clip geometry.
    pub fn apply_material(
        &mut self,
        ctx: &mut GfxContext,
        material: BackdropMaterialSpec,
    ) -> GfxResult<()> {
        self.composition.apply_material(ctx, material)
    }

    /// Resizes the composition surface if needed and presents `scene` with
    /// automatic GPU device-loss recovery.
    pub fn present_scene(
        &mut self,
        ctx: &mut GfxContext,
        scene: &RenderScene,
        material: BackdropMaterialSpec,
    ) -> GfxResult<PresentOutcome> {
        let dpi = self.window.dpi();
        let (w_px, h_px) = self.window.client_size_px();
        if w_px > 0 && h_px > 0 {
            self.composition.resize(ctx, w_px, h_px, dpi, material)?;
        }
        self.composition
            .draw_scene_with_recovery(ctx, scene, dpi, material)
    }

    /// Updates the AccessKit UI Automation accessibility tree for this overlay.
    pub fn update_a11y_tree(&self, snapshot: A11yTreeSnapshot) {
        self.window.update_a11y_tree(snapshot);
    }

    /// Shows (`SW_SHOWNOACTIVATE`) or hides (`SW_HIDE`) the overlay window.
    pub fn set_visible(&self, visible: bool) {
        self.window.set_visible(visible);
    }

    /// Updates physical bounds and Z-order without activating the window.
    pub fn set_bounds_and_z_order(&self, bounds: RectPx, z_order: WindowZOrder) -> GfxResult<()> {
        self.window.set_bounds_and_z_order(bounds, z_order)
    }
}

/// Waits for the next DWM composition VSync tick (`DwmFlush`) during active
/// spring/magnification animations (`TECHNICAL_DESIGN.md` Section 3).
pub fn dwm_flush() -> GfxResult<()> {
    // SAFETY: `DwmFlush` takes no pointers and synchronizes the calling thread
    // to the next DWM composition frame.
    let hr = unsafe { DwmFlush() };
    if hr < 0 {
        return Err(GfxError::Composition {
            api: "DwmFlush",
            detail: format!("HRESULT 0x{:08X}", hr as u32),
        });
    }
    Ok(())
}

fn z_order_to_hwnd(z_order: WindowZOrder) -> HWND {
    match z_order {
        WindowZOrder::Topmost => HWND_TOPMOST,
        WindowZOrder::Bottom => HWND_BOTTOM,
        WindowZOrder::Above(WindowId(0)) => HWND_NOTOPMOST,
        WindowZOrder::Above(WindowId(raw)) => raw as usize as HWND,
    }
}

fn handle_overlay_message(
    shared: &Rc<RefCell<OverlaySharedState>>,
    raw_hwnd: *mut c_void,
    msg: u32,
    wparam: usize,
    lparam: isize,
) -> Option<isize> {
    match msg as i32 {
        WM_GETOBJECT => {
            // Release RefCell borrow BEFORE invoking `UiaReturnRawElementProvider`
            // so re-entrant `WM_GETOBJECT` messages never trigger a borrow panic.
            let pending = {
                let Ok(mut state) = shared.try_borrow_mut() else {
                    return None;
                };
                state
                    .a11y
                    .as_mut()
                    .and_then(|adapter| adapter.prepare_wm_getobject(wparam, lparam))
            };
            pending.map(|resp| resp.into_lresult())
        }
        WM_NCHITTEST => {
            let Ok(state) = shared.try_borrow() else {
                return None;
            };
            let screen_x = (lparam & 0xFFFF) as i16 as i32;
            let screen_y = ((lparam >> 16) & 0xFFFF) as i16 as i32;
            let mut pt = POINT {
                x: screen_x,
                y: screen_y,
            };
            let hwnd = raw_hwnd.cast::<crate::bindings::HWND__>();
            // SAFETY: `hwnd` is the live window receiving `WM_NCHITTEST` and
            // `pt` is a valid writable `POINT`.
            let ok = unsafe { ScreenToClient(hwnd, &mut pt) };
            if ok == 0 {
                return None;
            }
            let decision = state.hit_test.evaluate_px(pt.x, pt.y, state.dpi);
            Some(match decision {
                HitTestDecision::Client => HTCLIENT as isize,
                HitTestDecision::Transparent => HTTRANSPARENT as isize,
            })
        }
        WM_DPICHANGED => {
            let new_dpi = DpiScale::from_dpi((wparam & 0xFFFF) as u32);
            if let Ok(mut state) = shared.try_borrow_mut() {
                state.dpi = new_dpi;
                if let Some(adapter) = state.a11y.as_mut() {
                    adapter.set_dpi(new_dpi);
                }
            }
            None
        }
        WM_SETFOCUS | WM_KILLFOCUS => {
            let is_focused = msg as i32 == WM_SETFOCUS;
            let queued = {
                let Ok(mut state) = shared.try_borrow_mut() else {
                    return None;
                };
                state
                    .a11y
                    .as_mut()
                    .and_then(|adapter| adapter.update_focus(is_focused))
            };
            if let Some(events) = queued {
                events.raise();
            }
            None
        }
        WM_WINDOWPOSCHANGING => {
            let Ok(state) = shared.try_borrow() else {
                return None;
            };
            if state.lock_bottom_z_order && lparam != 0 {
                let wp = lparam as *mut WINDOWPOS;
                // SAFETY: Windows guarantees `lparam` points to a valid writable
                // `WINDOWPOS` struct during `WM_WINDOWPOSCHANGING`.
                unsafe {
                    (*wp).flags |= SWP_NOZORDER as u32;
                }
            }
            None
        }
        _ => None,
    }
}
