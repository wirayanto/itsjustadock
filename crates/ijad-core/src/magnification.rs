//! Parabolic and cosine Dock magnification wave solver (`RESEARCH.md` Topic 45).
//!
//! Layout positions are anchored symmetrically around the Dock axis center
//! (`0.0` DIP) in floating point so adjacent icons expand cleanly inside a
//! pre-padded headroom HWND with zero 1 px jitter.

use std::f32::consts::PI;

use serde::{Deserialize, Serialize};

/// Falloff curve shape for Dock icon magnification around the cursor.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MagnificationCurve {
    /// Smooth raised-cosine bell: `0.5 * (1 + cos(pi * u))` (`C1` continuous at boundary).
    #[default]
    Cosine,
    /// Smooth parabolic bell: `(1 - u^2)^2` (`C1` continuous at boundary).
    Parabolic,
}

/// Configuration for Dock magnification wave calculation.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct MagnificationConfig {
    /// Resting icon size in DIPs (e.g., `48.0`).
    pub base_icon_size: f32,
    /// Peak magnification multiplier at zero cursor distance (e.g., `1.55` for `Glass`).
    pub max_scale: f32,
    /// Distance in DIPs beyond which items remain at `1.0x` scale (e.g., `144.0`).
    pub influence_radius: f32,
    /// Inter-icon spacing in DIPs at resting scale (e.g., `8.0`).
    pub spacing: f32,
    /// Falloff curve shape.
    pub curve: MagnificationCurve,
}

impl Default for MagnificationConfig {
    fn default() -> Self {
        Self {
            base_icon_size: 48.0,
            max_scale: 1.55,
            influence_radius: 144.0,
            spacing: 8.0,
            curve: MagnificationCurve::Cosine,
        }
    }
}

/// Computed layout for one Dock item along the main Dock axis.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct MagnificationItemLayout {
    /// Zero-based item index in the Dock strip.
    pub index: usize,
    /// Applied scale multiplier in `[1.0, max_scale]`.
    pub scale: f32,
    /// Rendered icon size in DIPs (`base_icon_size * scale`).
    pub size: f32,
    /// Center position along the Dock axis in DIPs relative to Dock center `0.0`.
    pub center: f32,
}

/// Complete single-frame Dock magnification layout result.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DockMagnificationLayout {
    /// Per-item scales, sizes, and centered axis positions.
    pub items: Vec<MagnificationItemLayout>,
    /// Total occupied length along the Dock main axis in DIPs.
    pub total_length: f32,
    /// Maximum cross-axis icon extent in DIPs (`base_icon_size * max_scale`),
    /// used to size pre-padded zoom headroom HWNDs without runtime resizing.
    pub headroom_cross_size: f32,
}

/// Computes the instantaneous scale factor in `[1.0, max_scale]` for an item
/// at `distance_dip` from the cursor along the Dock axis.
#[must_use]
pub fn item_scale(distance_dip: f32, config: &MagnificationConfig) -> f32 {
    let max_scale = if config.max_scale.is_finite() {
        config.max_scale.max(1.0)
    } else {
        1.0
    };
    let radius = if config.influence_radius.is_finite() {
        config.influence_radius
    } else {
        0.0
    };

    if max_scale <= 1.0 || radius <= 0.0 || !distance_dip.is_finite() {
        return 1.0;
    }

    let u = (distance_dip.abs() / radius).clamp(0.0, 1.0);
    if u >= 1.0 {
        return 1.0;
    }

    let weight = match config.curve {
        MagnificationCurve::Cosine => 0.5 * (1.0 + (PI * u).cos()),
        MagnificationCurve::Parabolic => {
            let t = 1.0 - u * u;
            t * t
        }
    };

    1.0 + (max_scale - 1.0) * weight
}

/// Computes symmetric, center-anchored floating-point DIP layout for `item_count`
/// Dock items given an optional cursor position relative to the Dock center (`0.0`).
#[must_use]
pub fn solve_dock_magnification(
    item_count: usize,
    cursor_axis_dip: Option<f32>,
    config: &MagnificationConfig,
) -> DockMagnificationLayout {
    let base_size = if config.base_icon_size.is_finite() {
        config.base_icon_size.max(0.0)
    } else {
        0.0
    };
    let max_scale = if config.max_scale.is_finite() {
        config.max_scale.max(1.0)
    } else {
        1.0
    };
    let spacing = if config.spacing.is_finite() {
        config.spacing.max(0.0)
    } else {
        0.0
    };
    let headroom_cross_size = base_size * max_scale;

    if item_count == 0 {
        return DockMagnificationLayout {
            items: Vec::new(),
            total_length: 0.0,
            headroom_cross_size,
        };
    }

    let step = f64::from(base_size) + f64::from(spacing);
    let base_total = item_count as f64 * f64::from(base_size)
        + (item_count.saturating_sub(1)) as f64 * f64::from(spacing);
    let base_start = -0.5 * base_total + 0.5 * f64::from(base_size);

    let mut scales = Vec::with_capacity(item_count);
    let mut total_length = (item_count.saturating_sub(1)) as f64 * f64::from(spacing);

    for idx in 0..item_count {
        let base_center = base_start + idx as f64 * step;
        let scale = match cursor_axis_dip {
            Some(cursor) if cursor.is_finite() => {
                item_scale((base_center - f64::from(cursor)) as f32, config)
            }
            _ => 1.0,
        };
        scales.push(scale);
        total_length += f64::from(base_size) * f64::from(scale);
    }

    let mut items = Vec::with_capacity(item_count);
    let mut cursor_pos = -0.5 * total_length;

    for (index, scale) in scales.into_iter().enumerate() {
        let size = f64::from(base_size) * f64::from(scale);
        let center = cursor_pos + 0.5 * size;
        items.push(MagnificationItemLayout {
            index,
            scale,
            size: size as f32,
            center: center as f32,
        });
        cursor_pos += size + f64::from(spacing);
    }

    DockMagnificationLayout {
        items,
        total_length: total_length as f32,
        headroom_cross_size,
    }
}
