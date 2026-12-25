//! Declarative DIP-space scene graph and Multi-HIG reference card builder.

mod primitives;
mod reference;

pub use primitives::{
    BackdropMaterialSpec, DebugOverlayStyle, DrawCommand, RenderScene, TextAlign, TextDrawStyle,
    VerticalAlign,
};
pub use reference::{
    REFERENCE_CARD_HEIGHT_DIP, REFERENCE_CARD_WIDTH_DIP, ReferenceCardFixture,
    build_reference_card_scene,
};
