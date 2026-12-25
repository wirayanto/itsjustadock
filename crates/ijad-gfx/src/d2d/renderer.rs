//! Shared Direct2D (`windows-canvas 0.101`) + DirectWrite (`windows-text 0.101`)
//! scene renderer enforcing `D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE` on every
//! per-pixel alpha surface (`AGENTS.md` Hard Never-Do #6).

#![cfg(windows)]

use ijad_core::{DpiScale, RectDip, Rgba8};
use windows_canvas::{ColorF, DrawingSession, Ellipse, GradientStop, Rect, RoundedRect, Vector2};
use windows_text::{
    FontFeature, FontWeight, ParagraphAlignment, TextAlignment, TextFormat, TextLayout, Trimming,
    WordWrapping,
};

use crate::device::GfxContext;
use crate::error::{GfxError, GfxResult};
use crate::scene::{DrawCommand, RenderScene, TextAlign, TextDrawStyle, VerticalAlign};
use crate::winrt_bindings::{
    D2D1_TEXT_ANTIALIAS_MODE, D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE, ID2D1RenderTarget,
};

/// Enforces `D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE` on `session` (zero ClearType on
/// transparent surfaces, `AGENTS.md` Hard Never-Do #6) and returns the verified
/// active mode queried back from Direct2D.
pub fn enforce_grayscale_text_aa(
    session: &DrawingSession<'_>,
) -> GfxResult<D2D1_TEXT_ANTIALIAS_MODE> {
    let target: ID2D1RenderTarget = session.to_interface().map_err(|err| GfxError::Direct2D {
        api: "DrawingSession::to_interface<ID2D1RenderTarget>",
        detail: err.to_string(),
    })?;

    // SAFETY: `target` is a valid, live COM `ID2D1RenderTarget` borrowed from the
    // active Direct2D `DrawingSession` inside a `BeginDraw`..`EndDraw` bracket on
    // the owning STA/render thread.
    let active = unsafe {
        target.SetTextAntialiasMode(D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE);
        target.GetTextAntialiasMode()
    };
    Ok(active)
}

/// Applies `dpi` to the underlying Direct2D render target so all drawing commands
/// execute in device-independent pixels (DIPs).
pub fn set_session_dpi(session: &DrawingSession<'_>, dpi: DpiScale) -> GfxResult<()> {
    let target: ID2D1RenderTarget = session.to_interface().map_err(|err| GfxError::Direct2D {
        api: "DrawingSession::to_interface<ID2D1RenderTarget>",
        detail: err.to_string(),
    })?;
    let dpi_f32 = dpi.dpi() as f32;
    // SAFETY: `target` is a live `ID2D1RenderTarget` inside an active draw pass;
    // `DpiScale` guarantees positive clamped DPI (`48..=480`).
    unsafe {
        target.SetDpi(dpi_f32, dpi_f32);
    }
    Ok(())
}

/// Renders a complete declarative [`RenderScene`] into an active Direct2D
/// [`DrawingSession`], shared identically between live DirectComposition windows
/// and headless WARP off-screen golden snapshots.
pub fn render_scene_into_session(
    ctx: &mut GfxContext,
    session: &DrawingSession<'_>,
    scene: &RenderScene,
    dpi: DpiScale,
) -> GfxResult<()> {
    set_session_dpi(session, dpi)?;
    let aa_mode = enforce_grayscale_text_aa(session)?;
    if aa_mode != D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE {
        return Err(GfxError::Direct2D {
            api: "ID2D1RenderTarget::SetTextAntialiasMode",
            detail: format!("expected GRAYSCALE text antialiasing, got {aa_mode:?}"),
        });
    }

    session.clear(rgba8_to_color_f(scene.clear_color));

    for cmd in &scene.commands {
        execute_draw_command(ctx, session, cmd)?;
    }

    for debug_cmd in scene.debug_overlay_commands() {
        execute_draw_command(ctx, session, &debug_cmd)?;
    }

    Ok(())
}

fn execute_draw_command(
    ctx: &mut GfxContext,
    session: &DrawingSession<'_>,
    command: &DrawCommand,
) -> GfxResult<()> {
    match command {
        DrawCommand::Clear(color) => {
            session.clear(rgba8_to_color_f(*color));
            Ok(())
        }
        DrawCommand::FillRect { rect, color } => {
            if rect.is_empty() {
                return Ok(());
            }
            let brush = create_solid_brush(session, *color)?;
            session.fill_rect(&rect_dip_to_d2d(*rect), &brush);
            Ok(())
        }
        DrawCommand::StrokeRect {
            rect,
            color,
            stroke_width_dip,
        } => {
            if rect.is_empty() || *stroke_width_dip <= 0.0 {
                return Ok(());
            }
            let brush = create_solid_brush(session, *color)?;
            session.draw_rect(&rect_dip_to_d2d(*rect), &brush, *stroke_width_dip);
            Ok(())
        }
        DrawCommand::FillRoundedRect {
            rect,
            radius_dip,
            smoothing,
            color,
        } => {
            if rect.is_empty() {
                return Ok(());
            }
            let brush = create_solid_brush(session, *color)?;
            if *smoothing > f32::EPSILON && *radius_dip > f32::EPSILON {
                let device = ctx.gpu_device().clone();
                let generation = ctx.generation();
                let path = ctx.squircles_mut().get_or_build(
                    &device,
                    generation,
                    *rect,
                    *radius_dip,
                    *smoothing,
                )?;
                session.fill_path(&path, &brush);
            } else {
                let rounded = RoundedRect::uniform(rect_dip_to_d2d(*rect), radius_dip.max(0.0));
                session.fill_rounded_rect(&rounded, &brush);
            }
            Ok(())
        }
        DrawCommand::StrokeRoundedRect {
            rect,
            radius_dip,
            smoothing,
            color,
            stroke_width_dip,
        } => {
            if rect.is_empty() || *stroke_width_dip <= 0.0 {
                return Ok(());
            }
            let brush = create_solid_brush(session, *color)?;
            if *smoothing > f32::EPSILON && *radius_dip > f32::EPSILON {
                let device = ctx.gpu_device().clone();
                let generation = ctx.generation();
                let path = ctx.squircles_mut().get_or_build(
                    &device,
                    generation,
                    *rect,
                    *radius_dip,
                    *smoothing,
                )?;
                session.draw_path(&path, &brush, *stroke_width_dip);
            } else {
                let rounded = RoundedRect::uniform(rect_dip_to_d2d(*rect), radius_dip.max(0.0));
                session.draw_rounded_rect(&rounded, &brush, *stroke_width_dip);
            }
            Ok(())
        }
        DrawCommand::StrokeSpecularRim {
            rect,
            radius_dip,
            smoothing,
            top_left_color,
            bottom_right_color,
            stroke_width_dip,
        } => {
            if rect.is_empty() || *stroke_width_dip <= 0.0 {
                return Ok(());
            }
            let stops = [
                GradientStop::new(0.0, rgba8_to_color_f(*top_left_color)),
                GradientStop::new(0.55, rgba8_to_color_f(*bottom_right_color)),
                GradientStop::new(1.0, rgba8_to_color_f(*bottom_right_color)),
            ];
            let gradient = session
                .create_linear_gradient(
                    Vector2::new(rect.left(), rect.top()),
                    Vector2::new(rect.right(), rect.bottom()),
                    &stops,
                )
                .map_err(|err| GfxError::Direct2D {
                    api: "DrawingSession::create_linear_gradient",
                    detail: err.to_string(),
                })?;

            if *smoothing > f32::EPSILON && *radius_dip > f32::EPSILON {
                let device = ctx.gpu_device().clone();
                let generation = ctx.generation();
                let path = ctx.squircles_mut().get_or_build(
                    &device,
                    generation,
                    *rect,
                    *radius_dip,
                    *smoothing,
                )?;
                session.draw_path(&path, &gradient, *stroke_width_dip);
            } else {
                let rounded = RoundedRect::uniform(rect_dip_to_d2d(*rect), radius_dip.max(0.0));
                session.draw_rounded_rect(&rounded, &gradient, *stroke_width_dip);
            }
            Ok(())
        }
        DrawCommand::FillCircle {
            center,
            radius_dip,
            color,
        } => {
            if *radius_dip <= 0.0 {
                return Ok(());
            }
            let brush = create_solid_brush(session, *color)?;
            let ellipse = Ellipse::circle(Vector2::new(center.x, center.y), *radius_dip);
            session.fill_ellipse(&ellipse, &brush);
            Ok(())
        }
        DrawCommand::DrawLine {
            start,
            end,
            color,
            stroke_width_dip,
        } => {
            if *stroke_width_dip <= 0.0 {
                return Ok(());
            }
            let brush = create_solid_brush(session, *color)?;
            session.draw_line(
                Vector2::new(start.x, start.y),
                Vector2::new(end.x, end.y),
                &brush,
                *stroke_width_dip,
            );
            Ok(())
        }
        DrawCommand::DrawBitmap { key, dest, opacity } => {
            if dest.is_empty() || *opacity <= 0.0 {
                return Ok(());
            }
            let generation = ctx.generation();
            let resolved = ctx.bitmaps_mut().resolve(
                key,
                generation,
                |missing_key| {
                    Err(GfxError::BitmapFormat {
                        reason: format!(
                            "bitmap `{}` ({}x{}@{}dpi) missing from Tier-1 CPU cache",
                            missing_key.id,
                            missing_key.width_px,
                            missing_key.height_px,
                            missing_key.dpi
                        ),
                    })
                },
                |cpu| {
                    session
                        .create_bitmap(cpu.premultiplied_bgra(), cpu.width_px(), cpu.height_px())
                        .map_err(|err| GfxError::Direct2D {
                            api: "DrawingSession::create_bitmap",
                            detail: err.to_string(),
                        })
                },
            )?;
            session.draw_bitmap(&resolved, &rect_dip_to_d2d(*dest), opacity.clamp(0.0, 1.0));
            Ok(())
        }
        DrawCommand::DrawText { text, rect, style } => {
            if text.is_empty() || rect.is_empty() {
                return Ok(());
            }
            draw_styled_text(session, text, *rect, style)
        }
    }
}

fn draw_styled_text(
    session: &DrawingSession<'_>,
    text: &str,
    rect: RectDip,
    style: &TextDrawStyle,
) -> GfxResult<()> {
    let font_size = if style.font_size_dip.is_finite() && style.font_size_dip > 0.0 {
        style.font_size_dip
    } else {
        14.0
    };
    let weight = FontWeight(style.font_weight.clamp(1, 999));
    let align = match style.align {
        TextAlign::Leading => TextAlignment::Leading,
        TextAlign::Center => TextAlignment::Center,
        TextAlign::Trailing => TextAlignment::Trailing,
    };
    let valign = match style.vertical_align {
        VerticalAlign::Top => ParagraphAlignment::Leading,
        VerticalAlign::Center => ParagraphAlignment::Center,
        VerticalAlign::Bottom => ParagraphAlignment::Trailing,
    };

    let mut format = TextFormat::new(&style.font_family, font_size)
        .with_weight(weight)
        .with_alignment(align)
        .with_paragraph_alignment(valign);
    if style.single_line_ellipsis {
        format = format
            .with_word_wrapping(WordWrapping::NoWrap)
            .with_trimming(Trimming::Character);
    }

    let mut layout = TextLayout::new(text, &format, rect.width.max(0.0), rect.height.max(0.0));
    if style.tabular_numerals {
        layout.set_font_features(.., &[FontFeature::new(b"tnum", 1)]);
    }

    let brush = create_solid_brush(session, style.color)?;
    session.draw_text_layout(Vector2::new(rect.left(), rect.top()), &layout, &brush);
    Ok(())
}

fn create_solid_brush(
    session: &DrawingSession<'_>,
    color: Rgba8,
) -> GfxResult<windows_canvas::Brush> {
    session
        .create_solid_brush(rgba8_to_color_f(color))
        .map_err(|err| GfxError::Direct2D {
            api: "DrawingSession::create_solid_brush",
            detail: err.to_string(),
        })
}

/// Converts an `ijad_core::Rgba8` color to a `windows_canvas::ColorF`.
#[must_use]
pub const fn rgba8_to_color_f(color: Rgba8) -> ColorF {
    ColorF::from_rgba8(color.r, color.g, color.b, color.a)
}

/// Converts an `ijad_core::RectDip` to a `windows_canvas::Rect`.
#[must_use]
pub fn rect_dip_to_d2d(rect: RectDip) -> Rect {
    Rect {
        left: rect.left(),
        top: rect.top(),
        right: rect.right(),
        bottom: rect.bottom(),
    }
}
