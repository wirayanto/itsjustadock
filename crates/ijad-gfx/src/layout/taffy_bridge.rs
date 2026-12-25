//! Cross-platform Taffy `0.17` DIP layout bridge (`TECHNICAL_DESIGN.md` Section 4,
//! `RESEARCH.md` Topic 50 & Topic 97).
//!
//! All Taffy computations run strictly in device-independent pixels (DIPs).
//! Physical pixel conversion happens only at the Win32/Direct2D surface boundary.

use std::collections::HashMap;

use ijad_core::{EdgeInsetsDip, PointDip, RectDip, ScreenEdge, SizeDip};
use taffy::prelude::{
    AvailableSpace, Dimension, Display, FlexDirection, LengthPercentage, LengthPercentageAuto,
    NodeId as TaffyNodeId, Rect as TaffyRect, Size as TaffySize, Style, TaffyTree,
};

use crate::error::{GfxError, GfxResult};

/// Strongly-typed handle referencing a node inside a [`LayoutTree`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct LayoutNodeId(pub TaffyNodeId);

/// Computed absolute DIP bounds and padding box for one laid-out Taffy node.
#[derive(Debug, Clone, PartialEq)]
pub struct ComputedNodeLayout {
    /// Node identifier inside the owning [`LayoutTree`].
    pub node: LayoutNodeId,
    /// Optional human-readable tag used by `--debug-overlay` HUDs and hit-testing.
    pub tag: Option<String>,
    /// Absolute border-box rectangle in root-local DIPs.
    pub bounds: RectDip,
    /// Absolute content-box rectangle inside padding & border insets, in DIPs.
    pub content_bounds: RectDip,
    /// Nesting depth (`0` for root).
    pub depth: u32,
    /// Whether this node participates in pointer hit-testing.
    pub hit_testable: bool,
}

/// Optional metadata attached to each Taffy node.
#[derive(Debug, Clone, Default)]
pub struct LayoutNodeMeta {
    /// Debug / semantic tag (e.g., `"dock.strip"`, `"zone.header"`, `"widget.card"`).
    pub tag: Option<String>,
    /// Whether pointer hit-testing should consider this node.
    pub hit_testable: bool,
    /// Optional intrinsic leaf size hint in DIPs (used when style dimensions are `Auto`).
    pub intrinsic_size: Option<SizeDip>,
}

/// Flattened, deterministic layout computation output ready for Direct2D rendering,
/// `WM_NCHITTEST` hit-testing, AccessKit bounds, and `--debug-overlay` wireframes.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct LayoutSnapshot {
    /// Computed root bounding rectangle in DIPs.
    pub root_bounds: RectDip,
    /// Pre-order list of computed nodes (root first, children in paint order).
    pub nodes: Vec<ComputedNodeLayout>,
    index: HashMap<LayoutNodeId, usize>,
}

impl LayoutSnapshot {
    /// Looks up the computed layout for a specific [`LayoutNodeId`].
    #[must_use]
    pub fn get(&self, node: LayoutNodeId) -> Option<&ComputedNodeLayout> {
        self.index.get(&node).and_then(|&idx| self.nodes.get(idx))
    }

    /// Returns the absolute DIP bounding box for `node`, if present.
    #[must_use]
    pub fn bounds_of(&self, node: LayoutNodeId) -> Option<RectDip> {
        self.get(node).map(|entry| entry.bounds)
    }

    /// Returns the topmost (deepest paint-order) hit-testable node containing `point`.
    #[must_use]
    pub fn hit_test(&self, point: PointDip) -> Option<&ComputedNodeLayout> {
        self.nodes
            .iter()
            .rev()
            .find(|entry| entry.hit_testable && entry.bounds.contains_point(point))
    }

    /// Returns all hit-testable bounding rectangles in DIPs (e.g., for `WM_NCHITTEST`
    /// headroom `HTTRANSPARENT` pass-through regions).
    #[must_use]
    pub fn hit_regions(&self) -> Vec<RectDip> {
        self.nodes
            .iter()
            .filter(|entry| entry.hit_testable && !entry.bounds.is_empty())
            .map(|entry| entry.bounds)
            .collect()
    }
}

/// Cross-platform Taffy `0.17` layout tree wrapper operating in DIPs.
pub struct LayoutTree {
    tree: TaffyTree<LayoutNodeMeta>,
}

impl Default for LayoutTree {
    fn default() -> Self {
        Self::new()
    }
}

impl LayoutTree {
    /// Creates an empty Taffy `0.17` layout tree.
    #[must_use]
    pub fn new() -> Self {
        Self {
            tree: TaffyTree::new(),
        }
    }

    /// Inserts a leaf node with `style` and metadata.
    pub fn new_leaf(&mut self, style: Style, meta: LayoutNodeMeta) -> GfxResult<LayoutNodeId> {
        self.tree
            .new_leaf_with_context(style, meta)
            .map(LayoutNodeId)
            .map_err(|err| GfxError::Layout {
                reason: err.to_string(),
            })
    }

    /// Inserts a container node owning ordered `children`.
    pub fn new_container(
        &mut self,
        style: Style,
        children: &[LayoutNodeId],
        meta: LayoutNodeMeta,
    ) -> GfxResult<LayoutNodeId> {
        let raw_children: Vec<TaffyNodeId> = children.iter().map(|id| id.0).collect();
        let node = self
            .tree
            .new_with_children(style, &raw_children)
            .map_err(|err| GfxError::Layout {
                reason: err.to_string(),
            })?;
        self.tree
            .set_node_context(node, Some(meta))
            .map_err(|err| GfxError::Layout {
                reason: err.to_string(),
            })?;
        Ok(LayoutNodeId(node))
    }

    /// Updates the [`Style`] of an existing node.
    pub fn set_style(&mut self, node: LayoutNodeId, style: Style) -> GfxResult<()> {
        self.tree
            .set_style(node.0, style)
            .map_err(|err| GfxError::Layout {
                reason: err.to_string(),
            })
    }

    /// Replaces the ordered children of a container node.
    pub fn set_children(
        &mut self,
        parent: LayoutNodeId,
        children: &[LayoutNodeId],
    ) -> GfxResult<()> {
        let raw_children: Vec<TaffyNodeId> = children.iter().map(|id| id.0).collect();
        self.tree
            .set_children(parent.0, &raw_children)
            .map_err(|err| GfxError::Layout {
                reason: err.to_string(),
            })
    }

    /// Computes layout for `root` inside `available_dip` (using intrinsic leaf
    /// size hints stored in [`LayoutNodeMeta::intrinsic_size`]) and returns a
    /// flattened [`LayoutSnapshot`] with absolute DIP coordinates.
    pub fn compute(
        &mut self,
        root: LayoutNodeId,
        available_dip: SizeDip,
    ) -> GfxResult<LayoutSnapshot> {
        let available = TaffySize {
            width: if available_dip.width > 0.0 {
                AvailableSpace::Definite(available_dip.width)
            } else {
                AvailableSpace::MaxContent
            },
            height: if available_dip.height > 0.0 {
                AvailableSpace::Definite(available_dip.height)
            } else {
                AvailableSpace::MaxContent
            },
        };

        self.tree
            .compute_layout_with_measure(root.0, available, |inputs, _node_id, meta, style| {
                taffy::compute_leaf_layout(
                    inputs,
                    style,
                    |_, _| 0.0,
                    |known_dimensions, _available_space| {
                        let intrinsic = meta
                            .as_ref()
                            .and_then(|m| m.intrinsic_size)
                            .unwrap_or_default();
                        TaffySize {
                            width: known_dimensions.width.unwrap_or(intrinsic.width),
                            height: known_dimensions.height.unwrap_or(intrinsic.height),
                        }
                    },
                )
            })
            .map_err(|err| GfxError::Layout {
                reason: err.to_string(),
            })?;

        self.snapshot(root)
    }

    /// Computes layout for `root` using an external leaf measure callback
    /// (for example, DirectWrite `TextLayout::metrics` measurement).
    pub fn compute_with_measure<F>(
        &mut self,
        root: LayoutNodeId,
        available_dip: SizeDip,
        mut measure_leaf: F,
    ) -> GfxResult<LayoutSnapshot>
    where
        F: FnMut(
            LayoutNodeId,
            Option<&LayoutNodeMeta>,
            TaffySize<Option<f32>>,
            TaffySize<AvailableSpace>,
        ) -> SizeDip,
    {
        let available = TaffySize {
            width: if available_dip.width > 0.0 {
                AvailableSpace::Definite(available_dip.width)
            } else {
                AvailableSpace::MaxContent
            },
            height: if available_dip.height > 0.0 {
                AvailableSpace::Definite(available_dip.height)
            } else {
                AvailableSpace::MaxContent
            },
        };

        self.tree
            .compute_layout_with_measure(root.0, available, |inputs, node_id, meta, style| {
                taffy::compute_leaf_layout(
                    inputs,
                    style,
                    |_, _| 0.0,
                    |known_dimensions, available_space| {
                        let measured = measure_leaf(
                            LayoutNodeId(node_id),
                            meta.as_deref(),
                            known_dimensions,
                            available_space,
                        );
                        TaffySize {
                            width: known_dimensions.width.unwrap_or(measured.width),
                            height: known_dimensions.height.unwrap_or(measured.height),
                        }
                    },
                )
            })
            .map_err(|err| GfxError::Layout {
                reason: err.to_string(),
            })?;

        self.snapshot(root)
    }

    fn snapshot(&self, root: LayoutNodeId) -> GfxResult<LayoutSnapshot> {
        let mut nodes = Vec::new();
        let mut index = HashMap::new();
        self.collect_recursive(root.0, 0.0, 0.0, 0, &mut nodes, &mut index)?;
        let root_bounds = nodes.first().map(|n| n.bounds).unwrap_or_default();
        Ok(LayoutSnapshot {
            root_bounds,
            nodes,
            index,
        })
    }

    fn collect_recursive(
        &self,
        node: TaffyNodeId,
        parent_x: f32,
        parent_y: f32,
        depth: u32,
        out: &mut Vec<ComputedNodeLayout>,
        index: &mut HashMap<LayoutNodeId, usize>,
    ) -> GfxResult<()> {
        let layout = self.tree.layout(node).map_err(|err| GfxError::Layout {
            reason: err.to_string(),
        })?;
        let abs_x = parent_x + layout.location.x;
        let abs_y = parent_y + layout.location.y;
        let bounds = RectDip::new(abs_x, abs_y, layout.size.width, layout.size.height);

        let inset_left = layout.padding.left + layout.border.left;
        let inset_top = layout.padding.top + layout.border.top;
        let inset_right = layout.padding.right + layout.border.right;
        let inset_bottom = layout.padding.bottom + layout.border.bottom;
        let content_bounds = RectDip::from_edges(
            bounds.left() + inset_left,
            bounds.top() + inset_top,
            bounds.right() - inset_right,
            bounds.bottom() - inset_bottom,
        );

        let meta = self.tree.get_node_context(node);
        let id = LayoutNodeId(node);
        let idx = out.len();
        out.push(ComputedNodeLayout {
            node: id,
            tag: meta.and_then(|m| m.tag.clone()),
            bounds,
            content_bounds,
            depth,
            hit_testable: meta.is_some_and(|m| m.hit_testable),
        });
        index.insert(id, idx);

        let children = self.tree.children(node).map_err(|err| GfxError::Layout {
            reason: err.to_string(),
        })?;
        for child in children {
            self.collect_recursive(child, abs_x, abs_y, depth.saturating_add(1), out, index)?;
        }
        Ok(())
    }
}

/// Converts [`ScreenEdge`] into the symmetric Taffy [`FlexDirection`] (`Row` for
/// `Top`/`Bottom`, `Column` for `Left`/`Right`) (`RESEARCH.md` Topic 50).
#[must_use]
pub const fn flex_direction_for_edge(edge: ScreenEdge) -> FlexDirection {
    if edge.is_horizontal() {
        FlexDirection::Row
    } else {
        FlexDirection::Column
    }
}

/// Converts DIP [`EdgeInsetsDip`] to a Taffy [`LengthPercentage`] rectangle.
#[must_use]
pub fn taffy_padding(insets: EdgeInsetsDip) -> TaffyRect<LengthPercentage> {
    TaffyRect {
        left: LengthPercentage::length(insets.left),
        right: LengthPercentage::length(insets.right),
        top: LengthPercentage::length(insets.top),
        bottom: LengthPercentage::length(insets.bottom),
    }
}

/// Converts DIP [`EdgeInsetsDip`] to a Taffy [`LengthPercentageAuto`] margin rectangle.
#[must_use]
pub fn taffy_margin(insets: EdgeInsetsDip) -> TaffyRect<LengthPercentageAuto> {
    TaffyRect {
        left: LengthPercentageAuto::length(insets.left),
        right: LengthPercentageAuto::length(insets.right),
        top: LengthPercentageAuto::length(insets.top),
        bottom: LengthPercentageAuto::length(insets.bottom),
    }
}

/// Helper building a flex container [`Style`] with symmetric edge orientation,
/// uniform gap, and DIP padding.
#[must_use]
pub fn edge_flex_style(edge: ScreenEdge, gap_dip: f32, padding: EdgeInsetsDip) -> Style {
    let gap = if gap_dip.is_finite() {
        gap_dip.max(0.0)
    } else {
        0.0
    };
    Style {
        display: Display::Flex,
        flex_direction: flex_direction_for_edge(edge),
        gap: TaffySize {
            width: LengthPercentage::length(gap),
            height: LengthPercentage::length(gap),
        },
        padding: taffy_padding(padding),
        ..Style::default()
    }
}

/// Helper building a fixed-size leaf [`Style`] in DIPs.
#[must_use]
pub fn fixed_dip_style(width_dip: f32, height_dip: f32) -> Style {
    let w = if width_dip.is_finite() {
        width_dip.max(0.0)
    } else {
        0.0
    };
    let h = if height_dip.is_finite() {
        height_dip.max(0.0)
    } else {
        0.0
    };
    Style {
        size: TaffySize {
            width: Dimension::length(w),
            height: Dimension::length(h),
        },
        ..Style::default()
    }
}
