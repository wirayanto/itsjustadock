//! Cross-platform Taffy `0.17` DIP layout bridge.

mod taffy_bridge;

pub use taffy_bridge::{
    ComputedNodeLayout, LayoutNodeId, LayoutNodeMeta, LayoutSnapshot, LayoutTree, edge_flex_style,
    fixed_dip_style, flex_direction_for_edge, taffy_margin, taffy_padding,
};
