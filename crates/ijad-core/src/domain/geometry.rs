//! Coordinate systems, DIP/physical-pixel conversion, and screen-edge primitives.
//!
//! Layout, TOML persistence, Taffy trees, and Direct2D drawing operate in
//! device-independent pixels (`*Dip`), converting to physical pixels (`*Px`)
//! only at the Win32 boundary (`PerMonitorV2` DPI).

use serde::{Deserialize, Serialize};

/// Baseline Windows logical DPI corresponding to 100% display scaling.
pub const STANDARD_DPI: u32 = 96;

/// Minimum supported DPI accepted by [`DpiScale::from_dpi`] (50% scale).
pub const MIN_DPI: u32 = 48;

/// Maximum supported DPI accepted by [`DpiScale::from_dpi`] (500% scale).
pub const MAX_DPI: u32 = 480;

/// Per-monitor DPI scaling factor (`96` = 100%, `144` = 150%, `192` = 200%).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct DpiScale {
    dpi: u32,
}

impl Default for DpiScale {
    fn default() -> Self {
        Self::STANDARD
    }
}

impl DpiScale {
    /// Standard 100% scale (`96` DPI).
    pub const STANDARD: Self = Self { dpi: STANDARD_DPI };

    /// Constructs a validated `DpiScale`, clamping anomalous OS values into
    /// `[MIN_DPI, MAX_DPI]` and falling back to [`STANDARD_DPI`] for `0`.
    #[must_use]
    pub const fn from_dpi(dpi: u32) -> Self {
        if dpi == 0 {
            Self::STANDARD
        } else if dpi < MIN_DPI {
            Self { dpi: MIN_DPI }
        } else if dpi > MAX_DPI {
            Self { dpi: MAX_DPI }
        } else {
            Self { dpi }
        }
    }

    /// Returns the raw integer DPI value (e.g., `96`, `120`, `144`, `192`).
    #[must_use]
    pub const fn dpi(self) -> u32 {
        self.dpi
    }

    /// Returns the floating-point scale multiplier (`dpi / 96.0`).
    #[must_use]
    pub fn scale_factor(self) -> f32 {
        self.dpi as f32 / STANDARD_DPI as f32
    }

    /// Converts a DIP measurement to physical pixels (rounded to nearest integer).
    #[must_use]
    pub fn dip_to_px(self, dip: f32) -> i32 {
        if !dip.is_finite() {
            return 0;
        }
        (dip * self.scale_factor()).round() as i32
    }

    /// Converts physical pixels to DIPs.
    #[must_use]
    pub fn px_to_dip(self, px: i32) -> f32 {
        px as f32 / self.scale_factor()
    }

    /// Converts a DIP rectangle into physical pixel bounds.
    #[must_use]
    pub fn rect_dip_to_px(self, rect: RectDip) -> RectPx {
        let left = self.dip_to_px(rect.left());
        let top = self.dip_to_px(rect.top());
        let right = self.dip_to_px(rect.right());
        let bottom = self.dip_to_px(rect.bottom());
        RectPx::new(left, top, right, bottom)
    }

    /// Converts physical pixel bounds into a DIP rectangle.
    #[must_use]
    pub fn rect_px_to_dip(self, rect: RectPx) -> RectDip {
        RectDip::from_edges(
            self.px_to_dip(rect.left),
            self.px_to_dip(rect.top),
            self.px_to_dip(rect.right),
            self.px_to_dip(rect.bottom),
        )
    }
}

/// 2D point in device-independent pixels (DIPs).
#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
pub struct PointDip {
    /// Horizontal coordinate in DIPs.
    pub x: f32,
    /// Vertical coordinate in DIPs.
    pub y: f32,
}

impl PointDip {
    /// Creates a new DIP point.
    #[must_use]
    pub const fn new(x: f32, y: f32) -> Self {
        Self { x, y }
    }
}

/// 2D dimensions in device-independent pixels (DIPs).
#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
pub struct SizeDip {
    /// Width in DIPs (non-negative).
    pub width: f32,
    /// Height in DIPs (non-negative).
    pub height: f32,
}

impl SizeDip {
    /// Creates a new DIP size, clamping negative or non-finite values to `0.0`.
    #[must_use]
    pub fn new(width: f32, height: f32) -> Self {
        Self {
            width: sanitize_non_negative(width),
            height: sanitize_non_negative(height),
        }
    }
}

/// Axis-aligned rectangle in device-independent pixels (DIPs).
#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
pub struct RectDip {
    /// Left origin in DIPs.
    pub x: f32,
    /// Top origin in DIPs.
    pub y: f32,
    /// Width in DIPs (non-negative).
    pub width: f32,
    /// Height in DIPs (non-negative).
    pub height: f32,
}

impl RectDip {
    /// Creates a rectangle with non-negative dimensions.
    #[must_use]
    pub fn new(x: f32, y: f32, width: f32, height: f32) -> Self {
        Self {
            x: sanitize_finite(x),
            y: sanitize_finite(y),
            width: sanitize_non_negative(width),
            height: sanitize_non_negative(height),
        }
    }

    /// Constructs a rectangle from `(left, top, right, bottom)` edges.
    #[must_use]
    pub fn from_edges(left: f32, top: f32, right: f32, bottom: f32) -> Self {
        let l = sanitize_finite(left);
        let t = sanitize_finite(top);
        let r = sanitize_finite(right);
        let b = sanitize_finite(bottom);
        Self {
            x: l,
            y: t,
            width: (r - l).max(0.0),
            height: (b - t).max(0.0),
        }
    }

    /// Left edge X coordinate.
    #[must_use]
    pub const fn left(self) -> f32 {
        self.x
    }

    /// Top edge Y coordinate.
    #[must_use]
    pub const fn top(self) -> f32 {
        self.y
    }

    /// Right edge X coordinate (`x + width`).
    #[must_use]
    pub fn right(self) -> f32 {
        self.x + self.width
    }

    /// Bottom edge Y coordinate (`y + height`).
    #[must_use]
    pub fn bottom(self) -> f32 {
        self.y + self.height
    }

    /// Horizontal center X coordinate.
    #[must_use]
    pub fn center_x(self) -> f32 {
        self.x + self.width * 0.5
    }

    /// Vertical center Y coordinate.
    #[must_use]
    pub fn center_y(self) -> f32 {
        self.y + self.height * 0.5
    }

    /// Center point of the rectangle.
    #[must_use]
    pub fn center(self) -> PointDip {
        PointDip::new(self.center_x(), self.center_y())
    }

    /// Returns `true` if width or height is zero.
    #[must_use]
    pub fn is_empty(self) -> bool {
        self.width <= 0.0 || self.height <= 0.0
    }

    /// Returns `true` if `point` lies inside `[left, right] × [top, bottom]`.
    #[must_use]
    pub fn contains_point(self, point: PointDip) -> bool {
        point.x >= self.left()
            && point.x <= self.right()
            && point.y >= self.top()
            && point.y <= self.bottom()
    }

    /// Returns `true` if `self` and `other` have a strictly positive overlap area.
    #[must_use]
    pub fn intersects(self, other: Self) -> bool {
        self.left() < other.right()
            && self.right() > other.left()
            && self.top() < other.bottom()
            && self.bottom() > other.top()
    }

    /// Returns the overlapping rectangle if `self` and `other` intersect.
    #[must_use]
    pub fn intersection(self, other: Self) -> Option<Self> {
        let left = self.left().max(other.left());
        let top = self.top().max(other.top());
        let right = self.right().min(other.right());
        let bottom = self.bottom().min(other.bottom());
        if right > left && bottom > top {
            Some(Self::from_edges(left, top, right, bottom))
        } else {
            None
        }
    }

    /// Translates the rectangle by `(dx, dy)` while preserving its size.
    #[must_use]
    pub fn translate(self, dx: f32, dy: f32) -> Self {
        Self::new(self.x + dx, self.y + dy, self.width, self.height)
    }

    /// Clamps the rectangle's position so it remains inside `bounds` whenever
    /// it fits; if wider/taller than `bounds`, pins its leading edge to `bounds`.
    #[must_use]
    pub fn clamp_within(self, bounds: Self) -> Self {
        let max_x = (bounds.right() - self.width).max(bounds.left());
        let max_y = (bounds.bottom() - self.height).max(bounds.top());
        Self {
            x: self.x.clamp(bounds.left(), max_x),
            y: self.y.clamp(bounds.top(), max_y),
            width: self.width,
            height: self.height,
        }
    }

    /// Shrinks each edge inward by `amount` DIPs (clamping dimensions at `0.0`).
    #[must_use]
    pub fn inset(self, amount: f32) -> Self {
        let a = sanitize_finite(amount);
        Self::from_edges(
            self.left() + a,
            self.top() + a,
            self.right() - a,
            self.bottom() - a,
        )
    }
}

/// Axis-aligned rectangle in physical screen pixels (`Win32 RECT` equivalent).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct RectPx {
    /// Left edge in physical pixels.
    pub left: i32,
    /// Top edge in physical pixels.
    pub top: i32,
    /// Exclusive right edge in physical pixels.
    pub right: i32,
    /// Exclusive bottom edge in physical pixels.
    pub bottom: i32,
}

impl RectPx {
    /// Creates a new physical pixel rectangle.
    #[must_use]
    pub const fn new(left: i32, top: i32, right: i32, bottom: i32) -> Self {
        Self {
            left,
            top,
            right,
            bottom,
        }
    }

    /// Creates a rectangle from origin `(x, y)` and `(width, height)`.
    #[must_use]
    pub const fn from_xywh(x: i32, y: i32, width: i32, height: i32) -> Self {
        let w = if width < 0 { 0 } else { width };
        let h = if height < 0 { 0 } else { height };
        Self {
            left: x,
            top: y,
            right: x.saturating_add(w),
            bottom: y.saturating_add(h),
        }
    }

    /// Rectangle width in physical pixels (never negative).
    #[must_use]
    pub const fn width(self) -> i32 {
        let diff = self.right.saturating_sub(self.left);
        if diff < 0 { 0 } else { diff }
    }

    /// Rectangle height in physical pixels (never negative).
    #[must_use]
    pub const fn height(self) -> i32 {
        let diff = self.bottom.saturating_sub(self.top);
        if diff < 0 { 0 } else { diff }
    }

    /// Returns `true` if width or height is zero.
    #[must_use]
    pub const fn is_empty(self) -> bool {
        self.right <= self.left || self.bottom <= self.top
    }

    /// Returns `true` if `(x, y)` lies inside `[left, right) × [top, bottom)`.
    #[must_use]
    pub const fn contains_point(self, x: i32, y: i32) -> bool {
        x >= self.left && x < self.right && y >= self.top && y < self.bottom
    }

    /// Returns `true` if `self` and `other` overlap with positive area.
    #[must_use]
    pub const fn intersects(self, other: Self) -> bool {
        self.left < other.right
            && self.right > other.left
            && self.top < other.bottom
            && self.bottom > other.top
    }

    /// Returns `true` if `self` covers `target` within `tolerance_px` on every
    /// edge (used for borderless fullscreen `DWMWA_EXTENDED_FRAME_BOUNDS` checks).
    #[must_use]
    pub const fn approx_covers(self, target: Self, tolerance_px: i32) -> bool {
        let tol = if tolerance_px < 0 { 0 } else { tolerance_px };
        self.left <= target.left.saturating_add(tol)
            && self.top <= target.top.saturating_add(tol)
            && self.right >= target.right.saturating_sub(tol)
            && self.bottom >= target.bottom.saturating_sub(tol)
    }
}

/// Four-sided padding or margin insets in DIPs.
#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
pub struct EdgeInsetsDip {
    /// Top inset in DIPs.
    pub top: f32,
    /// Right inset in DIPs.
    pub right: f32,
    /// Bottom inset in DIPs.
    pub bottom: f32,
    /// Left inset in DIPs.
    pub left: f32,
}

impl EdgeInsetsDip {
    /// Uniform inset on all four sides.
    #[must_use]
    pub fn uniform(value: f32) -> Self {
        let v = sanitize_non_negative(value);
        Self {
            top: v,
            right: v,
            bottom: v,
            left: v,
        }
    }

    /// Symmetric vertical and horizontal insets.
    #[must_use]
    pub fn symmetric(horizontal: f32, vertical: f32) -> Self {
        let h = sanitize_non_negative(horizontal);
        let v = sanitize_non_negative(vertical);
        Self {
            top: v,
            right: h,
            bottom: v,
            left: h,
        }
    }
}

/// Screen edge anchoring for Docks, AppBars, and Edge Trigger HWNDs.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ScreenEdge {
    /// Top horizontal monitor edge.
    Top,
    /// Bottom horizontal monitor edge.
    Bottom,
    /// Left vertical monitor edge.
    Left,
    /// Right vertical monitor edge.
    Right,
}

impl ScreenEdge {
    /// Returns `true` for `Top` or `Bottom`.
    #[must_use]
    pub const fn is_horizontal(self) -> bool {
        matches!(self, Self::Top | Self::Bottom)
    }

    /// Returns `true` for `Left` or `Right`.
    #[must_use]
    pub const fn is_vertical(self) -> bool {
        matches!(self, Self::Left | Self::Right)
    }

    /// Returns the opposing screen edge.
    #[must_use]
    pub const fn opposite(self) -> Self {
        match self {
            Self::Top => Self::Bottom,
            Self::Bottom => Self::Top,
            Self::Left => Self::Right,
            Self::Right => Self::Left,
        }
    }
}

fn sanitize_finite(value: f32) -> f32 {
    if value.is_finite() { value } else { 0.0 }
}

fn sanitize_non_negative(value: f32) -> f32 {
    if value.is_finite() {
        value.max(0.0)
    } else {
        0.0
    }
}
