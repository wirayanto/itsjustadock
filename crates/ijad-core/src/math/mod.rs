//! Pure deterministic mathematical solvers and perceptual color/WCAG math.

pub mod color;
pub mod magnification;
pub mod physics;
pub mod snap;

pub use color::{
    Rgba8, WCAG_AA_LARGE_TEXT, WCAG_AA_NORMAL_TEXT, WCAG_AAA_NORMAL_TEXT, WcagLevel,
    best_contrasting_text, contrast_ratio, evaluate_wcag, meets_wcag_aa_large,
    meets_wcag_aa_normal, meets_wcag_aaa_normal, relative_luminance,
};
pub use magnification::{
    DockMagnificationLayout, MagnificationConfig, MagnificationCurve, MagnificationItemLayout,
    item_scale, solve_dock_magnification,
};
pub use physics::{
    CubicBezier, DEFAULT_SETTLE_POSITION_EPSILON, DEFAULT_SETTLE_VELOCITY_EPSILON, SpringConfig,
    SpringState,
};
pub use snap::{
    DEFAULT_SNAP_THRESHOLD_DIP, SnapConfig, SnapGuide, SnapGuideKind, SnapGuideOrientation,
    SnapResult, solve_magnetic_snap,
};
