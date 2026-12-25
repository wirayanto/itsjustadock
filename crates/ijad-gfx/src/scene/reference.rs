//! Reference Multi-HIG Flavour card scene builder used by Phase 0 WARP golden
//! tests, device-loss recovery verification, and `--debug-overlay` checks.

use ijad_core::{DpiScale, EdgeInsetsDip, PointDip, RectDip, Rgba8, ScreenEdge, SizeDip};
use ijad_flavour::ResolvedTheme;
use taffy::prelude::{
    AlignItems, Dimension, Display, FlexDirection, JustifyContent, LengthPercentage, Size, Style,
};

use crate::cache::{BitmapCacheKey, CpuBitmap};
use crate::error::GfxResult;
use crate::layout::{LayoutNodeMeta, LayoutSnapshot, LayoutTree, edge_flex_style, fixed_dip_style};
use crate::scene::primitives::{
    DebugOverlayStyle, DrawCommand, RenderScene, TextAlign, TextDrawStyle, VerticalAlign,
};

/// Default logical reference card width in DIPs (`320 DIP`).
pub const REFERENCE_CARD_WIDTH_DIP: f32 = 320.0;
/// Default logical reference card height in DIPs (`112 DIP`).
pub const REFERENCE_CARD_HEIGHT_DIP: f32 = 112.0;

/// Complete reference fixture containing a Taffy-laid-out [`RenderScene`],
/// its [`LayoutSnapshot`], and seed CPU bitmaps for the 2-tier LRU cache.
#[derive(Debug, Clone)]
pub struct ReferenceCardFixture {
    /// Declarative render commands ready for WARP or live Composition surfaces.
    pub scene: RenderScene,
    /// Computed Taffy `0.17` DIP layout snapshot.
    pub layout: LayoutSnapshot,
    /// Seed CPU bitmaps referenced by [`DrawCommand::DrawBitmap`] in `scene`.
    pub bitmaps: Vec<(BitmapCacheKey, CpuBitmap)>,
}

/// Builds a deterministic Multi-HIG reference card exercising:
/// - Taffy `0.17` Flexbox layout in DIPs,
/// - `ResolvedTheme` surface tint, corner radius, G2 Squircle smoothing,
///   elevation border / `Glass` diagonal specular rim,
/// - 2-tier LRU bitmap badge rendering,
/// - DirectWrite grayscale typography (`windows-text`),
/// - Optional `--debug-overlay` Taffy wireframe boxes.
pub fn build_reference_card_scene(
    theme: &ResolvedTheme,
    dpi: DpiScale,
    debug_overlay: bool,
) -> GfxResult<ReferenceCardFixture> {
    let outer_size = SizeDip::new(REFERENCE_CARD_WIDTH_DIP, REFERENCE_CARD_HEIGHT_DIP);
    let pad = (theme.geometry.spacing_unit * 3.0).max(12.0);
    let gap = (theme.geometry.spacing_unit * 3.0).max(10.0);

    let mut tree = LayoutTree::new();

    let icon_node = tree.new_leaf(
        fixed_dip_style(48.0, 48.0),
        LayoutNodeMeta {
            tag: Some("card.icon".to_owned()),
            hit_testable: true,
            intrinsic_size: Some(SizeDip::new(48.0, 48.0)),
        },
    )?;

    let title_node = tree.new_leaf(
        Style {
            size: Size {
                width: Dimension::percent(1.0),
                height: Dimension::length((theme.typography.base_font_size * 1.45).ceil()),
            },
            ..Style::default()
        },
        LayoutNodeMeta {
            tag: Some("card.title".to_owned()),
            hit_testable: false,
            intrinsic_size: None,
        },
    )?;

    let subtitle_node = tree.new_leaf(
        Style {
            size: Size {
                width: Dimension::percent(1.0),
                height: Dimension::length((theme.typography.caption_font_size * 1.45).ceil()),
            },
            ..Style::default()
        },
        LayoutNodeMeta {
            tag: Some("card.subtitle".to_owned()),
            hit_testable: false,
            intrinsic_size: None,
        },
    )?;

    let text_col = tree.new_container(
        Style {
            display: Display::Flex,
            flex_direction: FlexDirection::Column,
            flex_grow: 1.0,
            justify_content: JustifyContent::CENTER,
            gap: Size {
                width: LengthPercentage::length(0.0),
                height: LengthPercentage::length(4.0),
            },
            ..Style::default()
        },
        &[title_node, subtitle_node],
        LayoutNodeMeta {
            tag: Some("card.text_col".to_owned()),
            hit_testable: false,
            intrinsic_size: None,
        },
    )?;

    let pill_node = tree.new_leaf(
        fixed_dip_style(10.0, 28.0),
        LayoutNodeMeta {
            tag: Some("card.indicator".to_owned()),
            hit_testable: false,
            intrinsic_size: Some(SizeDip::new(10.0, 28.0)),
        },
    )?;

    let mut card_style =
        edge_flex_style(ScreenEdge::Bottom, gap, EdgeInsetsDip::symmetric(pad, pad));
    card_style.align_items = AlignItems::CENTER;
    card_style.size = Size {
        width: Dimension::length(outer_size.width - 16.0),
        height: Dimension::length(outer_size.height - 16.0),
    };

    let card_node = tree.new_container(
        card_style,
        &[icon_node, text_col, pill_node],
        LayoutNodeMeta {
            tag: Some("card.surface".to_owned()),
            hit_testable: true,
            intrinsic_size: None,
        },
    )?;

    let root_node = tree.new_container(
        Style {
            display: Display::Flex,
            align_items: AlignItems::CENTER,
            justify_content: JustifyContent::CENTER,
            size: Size {
                width: Dimension::length(outer_size.width),
                height: Dimension::length(outer_size.height),
            },
            ..Style::default()
        },
        &[card_node],
        LayoutNodeMeta {
            tag: Some("card.root".to_owned()),
            hit_testable: false,
            intrinsic_size: None,
        },
    )?;

    let layout = tree.compute(root_node, outer_size)?;
    let card_rect = layout.bounds_of(card_node).unwrap_or_else(|| {
        RectDip::new(8.0, 8.0, outer_size.width - 16.0, outer_size.height - 16.0)
    });
    let icon_rect = layout
        .bounds_of(icon_node)
        .unwrap_or_else(|| RectDip::new(24.0, 32.0, 48.0, 48.0));
    let title_rect = layout
        .bounds_of(title_node)
        .unwrap_or_else(|| RectDip::new(84.0, 34.0, 180.0, 22.0));
    let subtitle_rect = layout
        .bounds_of(subtitle_node)
        .unwrap_or_else(|| RectDip::new(84.0, 58.0, 180.0, 18.0));
    let pill_rect = layout
        .bounds_of(pill_node)
        .unwrap_or_else(|| RectDip::new(280.0, 42.0, 10.0, 28.0));

    // Seed an accent-tinted icon badge in Tier-1 CPU bitmap memory at physical DPI size.
    let badge_w_px = dpi.dip_to_px(icon_rect.width).max(1) as u32;
    let badge_h_px = dpi.dip_to_px(icon_rect.height).max(1) as u32;
    let badge_key = BitmapCacheKey::new(
        format!("ref-badge:{}:{:?}", theme.flavour_id, theme.color_mode),
        badge_w_px,
        badge_h_px,
        dpi,
    );
    let badge_bitmap = build_gradient_badge_bitmap(
        badge_w_px,
        badge_h_px,
        dpi,
        theme.palette.accent,
        theme.palette.surface_elevated,
    )?;

    // Choose realistic wallpaper-independent surface fill for headless WARP verification:
    // composite translucent tint over surface_solid so Glass/Fluent/Breeze remain crisp.
    let surface_fill = theme.effective_surface_background();
    let radius = theme.geometry.corner_radius_lg;
    let smoothing = theme.geometry.corner_smoothing;

    let mut scene = RenderScene::new(outer_size).with_clear_color(Rgba8::TRANSPARENT);

    // 1. Primary card surface (G2 Squircle for Glass, fast RoundedRect for Fluent/Adwaita/Breeze).
    scene.push(DrawCommand::FillRoundedRect {
        rect: card_rect,
        radius_dip: radius,
        smoothing,
        color: surface_fill,
    });

    // 2. Elevated icon tile backing + cached bitmap icon.
    scene.push(DrawCommand::FillRoundedRect {
        rect: icon_rect,
        radius_dip: theme.geometry.corner_radius_sm,
        smoothing: smoothing * 0.5,
        color: theme.palette.surface_elevated,
    });
    scene.push(DrawCommand::DrawBitmap {
        key: badge_key.clone(),
        dest: icon_rect.inset(4.0),
        opacity: 1.0,
    });

    // 3. DirectWrite grayscale typography (title + metadata subtitle).
    let mut title_style = TextDrawStyle::primary_from_theme(theme);
    title_style.align = TextAlign::Leading;
    title_style.vertical_align = VerticalAlign::Center;
    scene.push(DrawCommand::DrawText {
        text: format!("ItsJustADock · {}", theme.flavour_name),
        rect: title_rect,
        style: title_style,
    });

    let mut subtitle_style = TextDrawStyle::secondary_from_theme(theme);
    subtitle_style.align = TextAlign::Leading;
    subtitle_style.vertical_align = VerticalAlign::Center;
    subtitle_style.tabular_numerals = true;
    scene.push(DrawCommand::DrawText {
        text: format!(
            "{:?} · {} DPI · blur {:.0}",
            theme.color_mode,
            dpi.dpi(),
            theme.material.blur_radius
        ),
        rect: subtitle_rect,
        style: subtitle_style,
    });

    // 4. Accent running-indicator pill + subtle active dot.
    scene.push(DrawCommand::FillRoundedRect {
        rect: pill_rect,
        radius_dip: pill_rect.width * 0.5,
        smoothing: 0.0,
        color: theme.palette.accent,
    });
    scene.push(DrawCommand::FillCircle {
        center: PointDip::new(pill_rect.center_x(), pill_rect.top() + 5.0),
        radius_dip: 2.0,
        color: theme.palette.accent_text,
    });

    // 5. Border / elevation stroke or Glass diagonal specular rim.
    let border_inset = card_rect.inset(theme.geometry.border_width * 0.5);
    if theme.material.specular_rim && !theme.accessibility.high_contrast {
        scene.push(DrawCommand::StrokeSpecularRim {
            rect: border_inset,
            radius_dip: (radius - theme.geometry.border_width * 0.5).max(0.0),
            smoothing,
            top_left_color: Rgba8::rgba(255, 255, 255, 165),
            bottom_right_color: theme.palette.border,
            stroke_width_dip: theme.geometry.border_width.max(1.25),
        });
    } else {
        scene.push(DrawCommand::StrokeRoundedRect {
            rect: border_inset,
            radius_dip: (radius - theme.geometry.border_width * 0.5).max(0.0),
            smoothing,
            color: theme.palette.border,
            stroke_width_dip: theme.geometry.border_width,
        });
    }

    if debug_overlay {
        scene.set_debug_layout(layout.clone(), DebugOverlayStyle::default());
    }

    Ok(ReferenceCardFixture {
        scene,
        layout,
        bitmaps: vec![(badge_key, badge_bitmap)],
    })
}

fn build_gradient_badge_bitmap(
    width_px: u32,
    height_px: u32,
    dpi: DpiScale,
    top_left: Rgba8,
    bottom_right: Rgba8,
) -> GfxResult<CpuBitmap> {
    let mut rgba = vec![0u8; (width_px as usize) * (height_px as usize) * 4];
    let denom_x = (width_px.saturating_sub(1)).max(1) as f32;
    let denom_y = (height_px.saturating_sub(1)).max(1) as f32;

    for y in 0..height_px {
        let ty = y as f32 / denom_y;
        for x in 0..width_px {
            let tx = x as f32 / denom_x;
            let t = ((tx + ty) * 0.5).clamp(0.0, 1.0);
            let lerp = |a: u8, b: u8| -> u8 {
                (f32::from(a) + (f32::from(b) - f32::from(a)) * t)
                    .round()
                    .clamp(0.0, 255.0) as u8
            };
            let idx = ((y as usize) * (width_px as usize) + (x as usize)) * 4;
            rgba[idx] = lerp(top_left.r, bottom_right.r);
            rgba[idx + 1] = lerp(top_left.g, bottom_right.g);
            rgba[idx + 2] = lerp(top_left.b, bottom_right.b);
            rgba[idx + 3] = 255;
        }
    }

    CpuBitmap::from_straight_rgba(width_px, height_px, dpi, &rgba)
}
