//! Windows Direct2D, DirectWrite, Squircle geometry caching, and Dual-Layer
//! DirectComposition (`HostBackdropBrush` + `CompositionDrawingSurface`) modules.

#[cfg(windows)]
mod composition;
#[cfg(windows)]
mod renderer;
#[cfg(windows)]
mod squircle_cache;

#[cfg(windows)]
pub use composition::{CompositionDispatcher, DualLayerComposition, PresentOutcome};
#[cfg(windows)]
pub use renderer::{
    enforce_grayscale_text_aa, rect_dip_to_d2d, render_scene_into_session, rgba8_to_color_f,
    set_session_dpi,
};
#[cfg(windows)]
pub use squircle_cache::{
    DEFAULT_SQUIRCLE_CACHE_ENTRIES, SquircleGeometryCache, build_d2d_squircle_path,
};
