//! Pure-Rust `--debug-overlay` diagnostic HUD scene & AccessKit tree builder
//! (`RESEARCH.md` Topic 97, `BUILD_PLAN.md` `P0-09`).
//!
//! Computes a deterministic Taffy `0.17` DIP layout, attaches the live
//! [`ijad_gfx::LayoutSnapshot`] wireframe overlay (`border_box` + `content_box`),
//! uses OpenType tabular numerals (`tnum`) with grayscale DirectWrite AA, respects
//! WCAG AA / High Contrast palettes from [`ijad_flavour::ResolvedTheme`], and
//! emits a synchronized [`ijad_gfx::A11yTreeSnapshot`].

use std::sync::Arc;

use accesskit::{NodeId, Role};
use fluent_bundle::FluentValue;
use ijad_core::{
    EdgeInsetsDip, FlavourId, GenerationId, ModuleKind, RectDip, ResolvedColorMode, SizeDip,
    TopologyFingerprint,
};
use ijad_flavour::ResolvedTheme;
use ijad_gfx::{
    A11yNodeSpec, A11yTreeSnapshot, BackdropMaterialSpec, DebugOverlayStyle, DrawCommand,
    GpuBackendKind, LayoutNodeMeta, LayoutTree, ROOT_NODE_ID, RenderScene, TextAlign,
    TextDrawStyle, VerticalAlign, fixed_dip_style, taffy_padding,
};
use ijad_ipc::ModuleStatus;
use taffy::prelude::{Display, FlexDirection, LengthPercentage, Size as TaffySize, Style};

use crate::i18n::Localizer;

/// Default `--debug-overlay` HUD logical width in DIPs.
pub const DEBUG_HUD_WIDTH_DIP: f32 = 360.0;
/// Default `--debug-overlay` HUD logical height in DIPs.
pub const DEBUG_HUD_HEIGHT_DIP: f32 = 252.0;

/// Live runtime telemetry rendered by the `--debug-overlay` HUD.
#[derive(Debug, Clone, PartialEq)]
pub struct DebugOverlayMetrics {
    /// Smoothed or last observed frame time in milliseconds.
    pub frame_time_ms: f32,
    /// Instantaneous or target frame rate (frames per second).
    pub fps: f32,
    /// Monotonic GPU `GenerationId` (`None` when GPU context is released at idle).
    pub gpu_generation: Option<GenerationId>,
    /// Active Direct3D backend (`None` when GPU context is released at idle).
    pub gpu_backend: Option<GpuBackendKind>,
    /// Whether Hybrid Fullscreen Auto-Pause is active on at least one monitor.
    pub fullscreen_active: bool,
    /// Number of monitors currently paused for fullscreen apps.
    pub fullscreen_paused_monitors: usize,
    /// Current process open Win32 kernel handle count (`GetProcessHandleCount`).
    pub process_handle_count: u32,
    /// Current process private commit / working-set usage in bytes.
    pub private_working_set_bytes: u64,
    /// Currently active Multi-HIG Flavour identifier.
    pub active_flavour: FlavourId,
    /// Number of connected physical monitors.
    pub monitor_count: usize,
    /// Active BLAKE3 EDID monitor topology fingerprint.
    pub topology_fingerprint: TopologyFingerprint,
    /// Live runtime states for Dock, Desktop Zones, and Widgets.
    pub modules: Vec<ModuleStatus>,
}

impl Default for DebugOverlayMetrics {
    fn default() -> Self {
        Self {
            frame_time_ms: 0.0,
            fps: 0.0,
            gpu_generation: None,
            gpu_backend: None,
            fullscreen_active: false,
            fullscreen_paused_monitors: 0,
            process_handle_count: 0,
            private_working_set_bytes: 0,
            active_flavour: FlavourId::fluent(),
            monitor_count: 0,
            topology_fingerprint: TopologyFingerprint::from_monitors(&[]),
            modules: Vec::new(),
        }
    }
}

/// Complete declarative output for one `--debug-overlay` frame.
#[derive(Debug, Clone)]
pub struct DebugOverlayFrame {
    /// Direct2D/WARP DIP scene with attached Taffy wireframe `debug_layout`.
    pub scene: RenderScene,
    /// Layer-A Composition backdrop material derived from the active theme.
    pub material: BackdropMaterialSpec,
    /// Synchronized AccessKit UI Automation accessibility tree snapshot.
    pub a11y: A11yTreeSnapshot,
    /// Localized telemetry text rows rendered inside the HUD (exposed for tests).
    pub lines: Vec<String>,
}

/// Builds a complete localized `--debug-overlay` HUD [`DebugOverlayFrame`]
/// (Taffy `0.17` Flexbox layout + Direct2D `RenderScene` + Taffy wireframe boxes
/// + AccessKit tree) from live metrics and the active [`ResolvedTheme`].
#[must_use]
pub fn build_debug_overlay_frame(
    metrics: &DebugOverlayMetrics,
    theme: &Arc<ResolvedTheme>,
    l10n: &Localizer,
) -> DebugOverlayFrame {
    let size_dip = SizeDip::new(DEBUG_HUD_WIDTH_DIP, DEBUG_HUD_HEIGHT_DIP);
    let title = l10n.text("debug-hud-title");
    let subtitle = l10n.text("debug-hud-subtitle");
    let lines = format_metric_lines(metrics, theme, l10n);

    // Build deterministic Taffy 0.17 column layout in DIPs.
    let mut layout = LayoutTree::new();
    let pad = theme.geometry.spacing_unit.max(8.0);
    let inner_width = (size_dip.width - pad * 2.0).max(120.0);

    let mut row_ids = Vec::with_capacity(2 + lines.len());

    if let Ok(title_id) = layout.new_leaf(
        fixed_dip_style(inner_width, 22.0),
        LayoutNodeMeta {
            tag: Some("debug_hud.title".to_owned()),
            hit_testable: false,
            intrinsic_size: Some(SizeDip::new(inner_width, 22.0)),
        },
    ) {
        row_ids.push(title_id);
    }

    if let Ok(sub_id) = layout.new_leaf(
        fixed_dip_style(inner_width, 16.0),
        LayoutNodeMeta {
            tag: Some("debug_hud.subtitle".to_owned()),
            hit_testable: false,
            intrinsic_size: Some(SizeDip::new(inner_width, 16.0)),
        },
    ) {
        row_ids.push(sub_id);
    }

    for idx in 0..lines.len() {
        if let Ok(row_id) = layout.new_leaf(
            fixed_dip_style(inner_width, 18.0),
            LayoutNodeMeta {
                tag: Some(format!("debug_hud.metric.{idx}")),
                hit_testable: false,
                intrinsic_size: Some(SizeDip::new(inner_width, 18.0)),
            },
        ) {
            row_ids.push(row_id);
        }
    }

    let root_style = Style {
        display: Display::Flex,
        flex_direction: FlexDirection::Column,
        padding: taffy_padding(EdgeInsetsDip::uniform(pad)),
        gap: TaffySize {
            width: LengthPercentage::length(0.0),
            height: LengthPercentage::length(4.0),
        },
        ..fixed_dip_style(size_dip.width, size_dip.height)
    };

    let snapshot = layout
        .new_container(
            root_style,
            &row_ids,
            LayoutNodeMeta {
                tag: Some("debug_hud.root".to_owned()),
                hit_testable: false,
                intrinsic_size: Some(size_dip),
            },
        )
        .and_then(|root| layout.compute(root, size_dip))
        .unwrap_or_default();

    let radius = theme.geometry.corner_radius_md;
    let smoothing = theme.geometry.corner_smoothing;
    let card_rect = RectDip::new(0.0, 0.0, size_dip.width, size_dip.height);

    let mut scene = RenderScene::new(size_dip);
    scene.push(DrawCommand::FillRoundedRect {
        rect: card_rect,
        radius_dip: radius,
        smoothing,
        color: theme.effective_surface_background(),
    });

    if theme.material.specular_rim && !theme.accessibility.high_contrast {
        scene.push(DrawCommand::StrokeSpecularRim {
            rect: card_rect.inset(0.5),
            radius_dip: (radius - 0.5).max(0.0),
            smoothing,
            top_left_color: ijad_core::Rgba8::rgba(255, 255, 255, 110),
            bottom_right_color: ijad_core::Rgba8::rgba(255, 255, 255, 28),
            stroke_width_dip: 1.0,
        });
    } else {
        scene.push(DrawCommand::StrokeRoundedRect {
            rect: card_rect.inset(theme.geometry.border_width * 0.5),
            radius_dip: radius,
            smoothing,
            color: theme.palette.border,
            stroke_width_dip: theme.geometry.border_width,
        });
    }

    let mut title_style = TextDrawStyle::primary_from_theme(theme);
    title_style.font_size_dip = (theme.typography.base_font_size + 1.0).min(18.0);
    title_style.align = TextAlign::Leading;
    title_style.vertical_align = VerticalAlign::Center;

    let mut subtitle_style = TextDrawStyle::secondary_from_theme(theme);
    subtitle_style.font_size_dip = theme.typography.caption_font_size;

    let mut mono_style = TextDrawStyle::primary_from_theme(theme);
    mono_style.font_family = theme.typography.mono_font.clone();
    mono_style.font_size_dip = theme.typography.caption_font_size;
    mono_style.font_weight = 500;
    mono_style.tabular_numerals = true;

    let mut a11y_nodes = Vec::with_capacity(3 + lines.len());
    let mut a11y_children = Vec::with_capacity(2 + lines.len());

    if let Some(node_id) = row_ids.first().copied()
        && let Some(rect) = snapshot.bounds_of(node_id)
    {
        scene.push(DrawCommand::DrawText {
            text: title.clone(),
            rect,
            style: title_style,
        });
        let aid = NodeId(2);
        a11y_children.push(aid);
        a11y_nodes.push(A11yNodeSpec::new(aid, Role::Heading, title.clone(), rect));
    }

    if let Some(node_id) = row_ids.get(1).copied()
        && let Some(rect) = snapshot.bounds_of(node_id)
    {
        scene.push(DrawCommand::DrawText {
            text: subtitle.clone(),
            rect,
            style: subtitle_style,
        });
        let aid = NodeId(3);
        a11y_children.push(aid);
        a11y_nodes.push(A11yNodeSpec::new(aid, Role::Label, subtitle.clone(), rect));
    }

    for (idx, text) in lines.iter().enumerate() {
        if let Some(node_id) = row_ids.get(2 + idx).copied()
            && let Some(rect) = snapshot.bounds_of(node_id)
        {
            scene.push(DrawCommand::DrawText {
                text: text.clone(),
                rect,
                style: mono_style.clone(),
            });
            let aid = NodeId((4 + idx) as u64);
            a11y_children.push(aid);
            a11y_nodes.push(A11yNodeSpec::new(aid, Role::Label, text.clone(), rect));
        }
    }

    // Attach the Taffy layout snapshot so `--debug-overlay` draws live border/content wireframes.
    scene.set_debug_layout(snapshot, DebugOverlayStyle::default());

    let root_a11y = A11yNodeSpec::new(ROOT_NODE_ID, Role::Window, title, card_rect)
        .with_description(subtitle)
        .with_children(a11y_children);
    a11y_nodes.insert(0, root_a11y);

    let a11y = A11yTreeSnapshot {
        root_id: ROOT_NODE_ID,
        focus_id: ROOT_NODE_ID,
        nodes: a11y_nodes,
    };

    let material = BackdropMaterialSpec::from_theme(theme, radius);

    DebugOverlayFrame {
        scene,
        material,
        a11y,
        lines,
    }
}

fn format_metric_lines(
    metrics: &DebugOverlayMetrics,
    theme: &ResolvedTheme,
    l10n: &Localizer,
) -> Vec<String> {
    let frame_ms = format!("{:.2}", metrics.frame_time_ms.max(0.0));
    let fps = format!("{:.1}", metrics.fps.max(0.0));
    let frame_line = l10n.format(
        "debug-hud-frame",
        &[
            ("frame_ms", FluentValue::from(frame_ms.as_str())),
            ("fps", FluentValue::from(fps.as_str())),
        ],
    );

    let generation = metrics
        .gpu_generation
        .map_or_else(|| "0".to_owned(), |g| g.raw().to_string());
    let backend = match metrics.gpu_backend {
        Some(GpuBackendKind::Hardware) => l10n.text("debug-hud-backend-hardware"),
        Some(GpuBackendKind::Warp) => l10n.text("debug-hud-backend-warp"),
        None => l10n.text("debug-hud-backend-uninitialized"),
    };
    let gpu_line = l10n.format(
        "debug-hud-gpu",
        &[
            ("generation", FluentValue::from(generation.as_str())),
            ("backend", FluentValue::from(backend.as_str())),
        ],
    );

    let fs_state = if metrics.fullscreen_active {
        l10n.text("state-paused")
    } else {
        l10n.text("state-off")
    };
    let fs_count = metrics.fullscreen_paused_monitors.to_string();
    let fullscreen_line = l10n.format(
        "debug-hud-fullscreen",
        &[
            ("state", FluentValue::from(fs_state.as_str())),
            ("count", FluentValue::from(fs_count.as_str())),
        ],
    );

    let handles = metrics.process_handle_count.to_string();
    let handles_line = l10n.format(
        "debug-hud-handles",
        &[("handles", FluentValue::from(handles.as_str()))],
    );

    let ram_mb = format!(
        "{:.2}",
        metrics.private_working_set_bytes as f64 / (1024.0 * 1024.0)
    );
    let ram_line = l10n.format(
        "debug-hud-ram",
        &[("ram_mb", FluentValue::from(ram_mb.as_str()))],
    );

    let mode = match theme.color_mode {
        ResolvedColorMode::Dark => "Dark",
        ResolvedColorMode::Light => "Light",
    };
    let flavour_line = l10n.format(
        "debug-hud-flavour",
        &[
            ("flavour", FluentValue::from(theme.flavour_name.as_str())),
            ("mode", FluentValue::from(mode)),
        ],
    );

    let monitors = metrics.monitor_count.to_string();
    let topo = metrics.topology_fingerprint.as_str();
    let short_topo = &topo[..topo.len().min(12)];
    let monitors_line = l10n.format(
        "debug-hud-monitors",
        &[
            ("monitors", FluentValue::from(monitors.as_str())),
            ("topology", FluentValue::from(short_topo)),
        ],
    );

    let dock_s = module_state_label(&metrics.modules, ModuleKind::Dock, l10n);
    let zones_s = module_state_label(&metrics.modules, ModuleKind::Zones, l10n);
    let widgets_s = module_state_label(&metrics.modules, ModuleKind::Widgets, l10n);
    let modules_line = l10n.format(
        "debug-hud-modules",
        &[
            ("dock", FluentValue::from(dock_s.as_str())),
            ("zones", FluentValue::from(zones_s.as_str())),
            ("widgets", FluentValue::from(widgets_s.as_str())),
        ],
    );

    vec![
        frame_line,
        gpu_line,
        fullscreen_line,
        handles_line,
        ram_line,
        flavour_line,
        monitors_line,
        modules_line,
    ]
}

fn module_state_label(modules: &[ModuleStatus], kind: ModuleKind, l10n: &Localizer) -> String {
    match modules.iter().find(|m| m.module == kind) {
        Some(status) if status.paused_for_fullscreen => l10n.text("state-paused"),
        Some(status) if status.running => l10n.text("state-active"),
        Some(status) if status.enabled => l10n.text("state-on"),
        _ => l10n.text("state-off"),
    }
}
