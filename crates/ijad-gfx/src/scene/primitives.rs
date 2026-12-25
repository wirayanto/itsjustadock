//! Cross-platform declarative Direct2D scene graph (`RenderScene`) shared
//! identically between live `CompositionDrawingSurface` windows and headless
//! Direct2D WARP golden rendering (`TECHNICAL_DESIGN.md` Section 4.2 & 4.4).

use ijad_core::{PointDip, RectDip, Rgba8, SizeDip};
use ijad_flavour::ResolvedTheme;

use crate::cache::BitmapCacheKey;
use crate::layout::LayoutSnapshot;

/// Horizontal text alignment mapped to `windows_text::TextAlignment`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub enum TextAlign {
    /// Leading edge (left in LTR).
    #[default]
    Leading,
    /// Horizontally centered.
    Center,
    /// Trailing edge (right in LTR).
    Trailing,
}

/// Vertical paragraph alignment mapped to `windows_text::ParagraphAlignment`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub enum VerticalAlign {
    /// Top edge.
    #[default]
    Top,
    /// Vertically centered.
    Center,
    /// Bottom edge.
    Bottom,
}

/// Typography styling for [`DrawCommand::DrawText`].
#[derive(Debug, Clone, PartialEq)]
pub struct TextDrawStyle {
    /// Font family name (e.g., `"Segoe UI Variable"`, `"Inter Variable"`, `"Noto Sans Variable"`).
    pub font_family: String,
    /// Font size in DIPs.
    pub font_size_dip: f32,
    /// OpenType weight (`1..=999`, default `400`).
    pub font_weight: u16,
    /// Text foreground color.
    pub color: Rgba8,
    /// Horizontal alignment.
    pub align: TextAlign,
    /// Vertical alignment.
    pub vertical_align: VerticalAlign,
    /// Single-line ellipsis truncation when `true`.
    pub single_line_ellipsis: bool,
    /// Enables OpenType `tnum` (tabular numerals) for clocks and sensor meters.
    pub tabular_numerals: bool,
}

impl TextDrawStyle {
    /// Builds a primary body text style derived from a [`ResolvedTheme`].
    #[must_use]
    pub fn primary_from_theme(theme: &ResolvedTheme) -> Self {
        Self {
            font_family: theme.typography.ui_font.clone(),
            font_size_dip: theme.typography.base_font_size,
            font_weight: 600,
            color: theme.palette.text_primary,
            align: TextAlign::Leading,
            vertical_align: VerticalAlign::Center,
            single_line_ellipsis: true,
            tabular_numerals: false,
        }
    }

    /// Builds a secondary caption text style derived from a [`ResolvedTheme`].
    #[must_use]
    pub fn secondary_from_theme(theme: &ResolvedTheme) -> Self {
        Self {
            font_family: theme.typography.ui_font.clone(),
            font_size_dip: theme.typography.caption_font_size,
            font_weight: 400,
            color: theme.palette.text_secondary,
            align: TextAlign::Leading,
            vertical_align: VerticalAlign::Center,
            single_line_ellipsis: true,
            tabular_numerals: false,
        }
    }
}

/// Single deterministic vector, bitmap, or text drawing command in DIPs.
#[derive(Debug, Clone, PartialEq)]
pub enum DrawCommand {
    /// Clears the target to `color` (transparent black for glass overlays).
    Clear(Rgba8),
    /// Fills an axis-aligned rectangle.
    FillRect {
        /// Destination bounds in DIPs.
        rect: RectDip,
        /// Fill color.
        color: Rgba8,
    },
    /// Strokes an axis-aligned rectangle outline.
    StrokeRect {
        /// Destination bounds in DIPs.
        rect: RectDip,
        /// Stroke color.
        color: Rgba8,
        /// Stroke width in DIPs.
        stroke_width_dip: f32,
    },
    /// Fills a rounded rectangle or G2 continuous-curvature Squircle (`smoothing > 0.0`).
    FillRoundedRect {
        /// Destination bounds in DIPs.
        rect: RectDip,
        /// Corner radius in DIPs.
        radius_dip: f32,
        /// Corner smoothing factor in `0.0..=1.0` (`0.0` = fast rounded rect, `> 0.0` = G2 Squircle).
        smoothing: f32,
        /// Fill color.
        color: Rgba8,
    },
    /// Strokes a rounded rectangle or G2 Squircle outline.
    StrokeRoundedRect {
        /// Destination bounds in DIPs.
        rect: RectDip,
        /// Corner radius in DIPs.
        radius_dip: f32,
        /// Corner smoothing factor in `0.0..=1.0`.
        smoothing: f32,
        /// Stroke color.
        color: Rgba8,
        /// Stroke width in DIPs.
        stroke_width_dip: f32,
    },
    /// Strokes a diagonal linear-gradient specular rim (`Glass` flavour highlight).
    StrokeSpecularRim {
        /// Destination bounds in DIPs.
        rect: RectDip,
        /// Corner radius in DIPs.
        radius_dip: f32,
        /// Corner smoothing factor in `0.0..=1.0`.
        smoothing: f32,
        /// Top-left highlight stop color.
        top_left_color: Rgba8,
        /// Bottom-right subtle rim stop color.
        bottom_right_color: Rgba8,
        /// Stroke width in DIPs (`1.0..=1.25` DIP typical for `Glass`).
        stroke_width_dip: f32,
    },
    /// Fills a circle.
    FillCircle {
        /// Circle center in DIPs.
        center: PointDip,
        /// Circle radius in DIPs.
        radius_dip: f32,
        /// Fill color.
        color: Rgba8,
    },
    /// Draws a straight line segment.
    DrawLine {
        /// Start point in DIPs.
        start: PointDip,
        /// End point in DIPs.
        end: PointDip,
        /// Stroke color.
        color: Rgba8,
        /// Stroke width in DIPs.
        stroke_width_dip: f32,
    },
    /// Draws a bitmap resolved through the 2-tier LRU bitmap cache.
    DrawBitmap {
        /// Cache lookup key (Tier 2 GPU hit -> Tier 1 CPU upload).
        key: BitmapCacheKey,
        /// Destination rectangle in DIPs.
        dest: RectDip,
        /// Draw opacity in `0.0..=1.0`.
        opacity: f32,
    },
    /// Draws DirectWrite text strictly using `D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE`.
    DrawText {
        /// UTF-8 string to render.
        text: String,
        /// Layout box in DIPs.
        rect: RectDip,
        /// Typography settings.
        style: TextDrawStyle,
    },
}

/// Optional Taffy wireframe overlay settings for `--debug-overlay` (`RESEARCH.md` Topic 97).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DebugOverlayStyle {
    /// Outline color for outer border boxes.
    pub border_box_color: Rgba8,
    /// Outline color for inner content boxes.
    pub content_box_color: Rgba8,
}

impl Default for DebugOverlayStyle {
    fn default() -> Self {
        Self {
            border_box_color: Rgba8::rgba(0x00, 0xD8, 0xFF, 0xCC),
            content_box_color: Rgba8::rgba(0xFF, 0xA8, 0x00, 0xAA),
        }
    }
}

/// Complete DIP-space render frame consumed identically by live DirectComposition
/// surfaces and the off-screen Direct2D WARP backend.
#[derive(Debug, Clone, PartialEq)]
pub struct RenderScene {
    /// Logical scene dimensions in DIPs.
    pub size_dip: SizeDip,
    /// Background clear color applied before drawing commands.
    pub clear_color: Rgba8,
    /// Ordered list of drawing commands (back-to-front paint order).
    pub commands: Vec<DrawCommand>,
    /// Optional Taffy layout snapshot rendered as wireframe boxes when `--debug-overlay` is active.
    pub debug_layout: Option<(LayoutSnapshot, DebugOverlayStyle)>,
}

impl RenderScene {
    /// Creates an empty transparent scene sized to `size_dip`.
    #[must_use]
    pub fn new(size_dip: SizeDip) -> Self {
        Self {
            size_dip,
            clear_color: Rgba8::TRANSPARENT,
            commands: Vec::new(),
            debug_layout: None,
        }
    }

    /// Sets the clear color applied at frame start.
    #[must_use]
    pub const fn with_clear_color(mut self, clear_color: Rgba8) -> Self {
        self.clear_color = clear_color;
        self
    }

    /// Appends a [`DrawCommand`] in back-to-front paint order.
    pub fn push(&mut self, command: DrawCommand) {
        self.commands.push(command);
    }

    /// Attaches a Taffy [`LayoutSnapshot`] for `--debug-overlay` bounding box visualization.
    pub fn set_debug_layout(&mut self, snapshot: LayoutSnapshot, style: DebugOverlayStyle) {
        self.debug_layout = Some((snapshot, style));
    }

    /// Emits wireframe [`DrawCommand`]s for an attached debug layout overlay, if present.
    #[must_use]
    pub fn debug_overlay_commands(&self) -> Vec<DrawCommand> {
        let Some((snapshot, style)) = &self.debug_layout else {
            return Vec::new();
        };
        let mut out = Vec::with_capacity(snapshot.nodes.len() * 2);
        for node in &snapshot.nodes {
            if !node.bounds.is_empty() {
                out.push(DrawCommand::StrokeRect {
                    rect: node.bounds,
                    color: style.border_box_color,
                    stroke_width_dip: 1.0,
                });
            }
            if !node.content_bounds.is_empty() && node.content_bounds != node.bounds {
                out.push(DrawCommand::StrokeRect {
                    rect: node.content_bounds,
                    color: style.content_box_color,
                    stroke_width_dip: 1.0,
                });
            }
        }
        out
    }
}

/// Backdrop configuration derived deterministically from [`ResolvedTheme`]
/// (`TECHNICAL_DESIGN.md` Section 4.2).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BackdropMaterialSpec {
    /// `true` when `blur_radius > 0.0` (`HostBackdropBrush` active); `false` for zero-cost solid color brush.
    pub use_host_backdrop: bool,
    /// Gaussian blur radius in DIPs (`0.0` disables backdrop sampling).
    pub blur_radius_dip: f32,
    /// Backdrop tint fill color.
    pub tint_color: Rgba8,
    /// Solid fallback color used when `use_host_backdrop == false`.
    pub solid_color: Rgba8,
    /// Outer corner radius in DIPs.
    pub corner_radius_dip: f32,
    /// Corner smoothing in `0.0..=1.0` (`0.0` = `CompositionRoundedRectangleGeometry`, `> 0.0` = G2 Squircle).
    pub corner_smoothing: f32,
}

impl BackdropMaterialSpec {
    /// Derives the Layer-A Composition backdrop specification from a [`ResolvedTheme`].
    #[must_use]
    pub fn from_theme(theme: &ResolvedTheme, corner_radius_dip: f32) -> Self {
        Self {
            use_host_backdrop: theme.material.use_host_backdrop && theme.material.blur_radius > 0.0,
            blur_radius_dip: theme.material.blur_radius,
            tint_color: theme.palette.surface_tint,
            solid_color: theme.effective_surface_background(),
            corner_radius_dip: if corner_radius_dip.is_finite() {
                corner_radius_dip.max(0.0)
            } else {
                0.0
            },
            corner_smoothing: theme.geometry.corner_smoothing,
        }
    }

    /// Returns `true` when Layer A can use `CompositionRoundedRectangleGeometry`
    /// instead of a custom G2 Squircle `CompositionPathGeometry`.
    #[must_use]
    pub fn uses_rounded_rect_clip_fast_path(self) -> bool {
        self.corner_smoothing <= f32::EPSILON
    }
}
