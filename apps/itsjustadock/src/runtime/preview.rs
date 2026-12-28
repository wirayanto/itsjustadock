//! Ephemeral 60 Hz `PreviewPatch` state and `ijad-ipc` -> `ijad-flavour`
//! override mapping (`TECHNICAL_DESIGN.md` §8).

use ijad_core::{Clock, FlavourId};
use ijad_flavour::{IconSetKind, IndicatorStyle, ThemeOverrides, TooltipStyle};
use ijad_ipc::{FlavourPreviewOverrides, PreviewPatch, PreviewPatchThrottler};

/// Active uncommitted preview state streamed from an isolated Settings UI
/// Named Pipe session. Automatically reverted if the session disconnects or
/// sends [`ijad_ipc::IpcCommand::RevertPreview`].
#[derive(Debug, Default)]
pub struct PreviewState {
    owner_session: Option<u64>,
    active_flavour: Option<FlavourId>,
    global_overrides: ThemeOverrides,
    throttler: PreviewPatchThrottler,
}

impl PreviewState {
    /// Creates an empty preview state with default 60 Hz throttling.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Returns `true` while an uncommitted ephemeral preview is active.
    #[must_use]
    pub const fn is_active(&self) -> bool {
        self.owner_session.is_some()
    }

    /// Returns the IPC session ID owning the current preview, if any.
    #[must_use]
    pub const fn owner_session(&self) -> Option<u64> {
        self.owner_session
    }

    /// Returns the ephemeral base flavour override, if active.
    #[must_use]
    pub const fn active_flavour(&self) -> Option<&FlavourId> {
        self.active_flavour.as_ref()
    }

    /// Merges the active ephemeral preview overrides on top of `base_overrides`
    /// (`theme.toml`) without mutating disk configuration.
    #[must_use]
    pub fn merged_global_overrides(&self, base: &ThemeOverrides) -> ThemeOverrides {
        if !self.is_active() {
            return base.clone();
        }
        merge_theme_overrides(base, &self.global_overrides)
    }

    /// Applies an incoming [`PreviewPatch`] for `session_id`, honoring the
    /// 60 Hz throttle window via `clock`. Returns `true` if the theme preview
    /// changed and needs immediate re-resolution.
    pub fn apply(&mut self, session_id: u64, patch: &PreviewPatch, clock: &dyn Clock) -> bool {
        let Some(emitted) = self.throttler.submit(patch.clone(), clock) else {
            return false;
        };
        match emitted {
            PreviewPatch::Flavour {
                active_flavour,
                overrides,
                ..
            } => {
                self.owner_session = Some(session_id);
                if let Some(flavour) = active_flavour {
                    self.active_flavour = Some(flavour);
                }
                self.global_overrides = convert_preview_overrides(&overrides);
                true
            }
            PreviewPatch::DockLayout { .. }
            | PreviewPatch::ZoneLayout { .. }
            | PreviewPatch::WidgetLayout { .. } => {
                self.owner_session = Some(session_id);
                false
            }
        }
    }

    /// Reverts any active preview, returning `true` if a preview was cleared.
    pub fn revert(&mut self) -> bool {
        if !self.is_active() {
            return false;
        }
        self.owner_session = None;
        self.active_flavour = None;
        self.global_overrides = ThemeOverrides::default();
        self.throttler.reset();
        true
    }

    /// Reverts active preview only if `session_id` owns it (called on Named
    /// Pipe session disconnect).
    pub fn revert_for_session(&mut self, session_id: u64) -> bool {
        if self.owner_session == Some(session_id) {
            self.revert()
        } else {
            false
        }
    }
}

/// Converts wire-level [`FlavourPreviewOverrides`] from `ijad-ipc` into
/// domain-level [`ThemeOverrides`] consumed by `ijad-flavour`'s 5-layer cascade.
#[must_use]
pub fn convert_preview_overrides(src: &FlavourPreviewOverrides) -> ThemeOverrides {
    ThemeOverrides {
        flavour_id: None,
        color_mode: src.color_mode,
        accent_source: src.accent_source,
        blur_radius: src.blur_radius,
        saturation: src.saturation,
        luminosity_blend: src.luminosity_blend,
        specular_rim: src.specular_rim,
        noise_opacity: src.noise_opacity,
        auto_defloat: src.auto_defloat,
        corner_smoothing: src.corner_smoothing,
        corner_radius_sm: src.corner_radius_sm,
        corner_radius_md: src.corner_radius_md,
        corner_radius_lg: src.corner_radius_lg,
        dock_floating_gap: src.dock_floating_gap,
        ui_font: src.ui_font.clone(),
        mono_font: src.mono_font.clone(),
        base_font_size: src.base_font_size,
        icon_set: src.icon_set.as_deref().and_then(parse_icon_set),
        icon_stroke_width: src.icon_stroke_width,
        indicator_style: src
            .indicator_style
            .as_deref()
            .and_then(parse_indicator_style),
        tooltip_style: src.tooltip_style.as_deref().and_then(parse_tooltip_style),
        magnification_enabled: src.magnification_enabled,
        magnification_scale: src.magnification_scale,
        eco_on_battery_saver: src.eco_on_battery_saver,
    }
}

fn merge_theme_overrides(base: &ThemeOverrides, patch: &ThemeOverrides) -> ThemeOverrides {
    ThemeOverrides {
        flavour_id: patch.flavour_id.clone().or_else(|| base.flavour_id.clone()),
        color_mode: patch.color_mode.or(base.color_mode),
        accent_source: patch.accent_source.or(base.accent_source),
        blur_radius: patch.blur_radius.or(base.blur_radius),
        saturation: patch.saturation.or(base.saturation),
        luminosity_blend: patch.luminosity_blend.or(base.luminosity_blend),
        specular_rim: patch.specular_rim.or(base.specular_rim),
        noise_opacity: patch.noise_opacity.or(base.noise_opacity),
        auto_defloat: patch.auto_defloat.or(base.auto_defloat),
        corner_smoothing: patch.corner_smoothing.or(base.corner_smoothing),
        corner_radius_sm: patch.corner_radius_sm.or(base.corner_radius_sm),
        corner_radius_md: patch.corner_radius_md.or(base.corner_radius_md),
        corner_radius_lg: patch.corner_radius_lg.or(base.corner_radius_lg),
        dock_floating_gap: patch.dock_floating_gap.or(base.dock_floating_gap),
        ui_font: patch.ui_font.clone().or_else(|| base.ui_font.clone()),
        mono_font: patch.mono_font.clone().or_else(|| base.mono_font.clone()),
        base_font_size: patch.base_font_size.or(base.base_font_size),
        icon_set: patch.icon_set.or(base.icon_set),
        icon_stroke_width: patch.icon_stroke_width.or(base.icon_stroke_width),
        indicator_style: patch.indicator_style.or(base.indicator_style),
        tooltip_style: patch.tooltip_style.or(base.tooltip_style),
        magnification_enabled: patch.magnification_enabled.or(base.magnification_enabled),
        magnification_scale: patch.magnification_scale.or(base.magnification_scale),
        eco_on_battery_saver: patch.eco_on_battery_saver.or(base.eco_on_battery_saver),
    }
}

fn parse_icon_set(raw: &str) -> Option<IconSetKind> {
    match raw.trim().to_ascii_lowercase().as_str() {
        "fluent_system" | "fluent" => Some(IconSetKind::FluentSystem),
        "lucide" => Some(IconSetKind::Lucide),
        _ => None,
    }
}

fn parse_indicator_style(raw: &str) -> Option<IndicatorStyle> {
    match raw.trim().to_ascii_lowercase().as_str() {
        "fluent_pill" | "pill" => Some(IndicatorStyle::FluentPill),
        "dot" => Some(IndicatorStyle::Dot),
        "outer_edge_bar" | "accent_bar" | "underline" | "bar" => Some(IndicatorStyle::OuterEdgeBar),
        _ => None,
    }
}

fn parse_tooltip_style(raw: &str) -> Option<TooltipStyle> {
    match raw.trim().to_ascii_lowercase().as_str() {
        "standard_card" | "fluent_card" | "card" => Some(TooltipStyle::StandardCard),
        "floating_pill_with_beak" | "floating_pill" | "pill" => {
            Some(TooltipStyle::FloatingPillWithBeak)
        }
        _ => None,
    }
}
