//! Headless Direct2D **WARP** off-screen backend and pure-Rust PNG golden comparator.

#[cfg(windows)]
mod backend;
mod png;

#[cfg(windows)]
pub use backend::{WarpRenderer, render_scene_warp};
pub use png::{
    GoldenDiffReport, RgbaImage, compare_golden_images, decode_rgba_png, encode_rgba_png,
};
