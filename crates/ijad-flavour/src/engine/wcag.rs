//! Automated WCAG 2.1 AA (`>= 4.5:1`) contrast validator for resolved themes
//! and flavour presets (`PRD.md` `FR-FLAVOURS-01`, `RESEARCH.md` Topics 109 & 120).

use ijad_core::{
    AccentSource, ColorMode, FlavourId, HighContrastPalette, OsAppearanceState, ResolvedColorMode,
    Rgba8, WCAG_AA_NORMAL_TEXT, WcagLevel, contrast_ratio, evaluate_wcag,
};
use serde::{Deserialize, Serialize};

use crate::engine::cascade::resolve_manifest;
use crate::error::{FlavourError, FlavourResult};
use crate::model::{FlavourManifest, ResolvedTheme, ThemeOverrides};

/// Semantic color pair evaluated by the WCAG 2.1 AA validator.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ContrastCheckKind {
    /// `text_primary` rendered over the effective surface background (`>= 4.5:1`).
    PrimaryTextOnSurface,
    /// `text_secondary` rendered over the effective surface background (`>= 4.5:1`).
    SecondaryTextOnSurface,
    /// `text_primary` rendered over `surface_elevated` (`>= 4.5:1`).
    PrimaryTextOnElevatedSurface,
    /// `text_secondary` rendered over `surface_elevated` (`>= 4.5:1`).
    SecondaryTextOnElevatedSurface,
    /// `accent_text` rendered over `accent` fill (`>= 4.5:1`).
    AccentTextOnAccent,
    /// `text_primary` rendered over protective `scrim` composited above a worst-case
    /// pure-white (`#FFFFFF`) wallpaper (`>= 4.5:1`).
    PrimaryTextOnScrimOverWhiteWallpaper,
    /// `text_secondary` rendered over protective `scrim` composited above a worst-case
    /// pure-white (`#FFFFFF`) wallpaper (`>= 4.5:1`).
    SecondaryTextOnScrimOverWhiteWallpaper,
    /// `text_primary` rendered over protective `scrim` composited above a worst-case
    /// pure-black (`#000000`) wallpaper (`>= 4.5:1`).
    PrimaryTextOnScrimOverBlackWallpaper,
    /// `text_secondary` rendered over protective `scrim` composited above a worst-case
    /// pure-black (`#000000`) wallpaper (`>= 4.5:1`).
    SecondaryTextOnScrimOverBlackWallpaper,
}

/// Result of evaluating a single foreground/background pair.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct ContrastCheckEntry {
    /// Which semantic surface/text pair was checked.
    pub kind: ContrastCheckKind,
    /// Foreground color evaluated.
    pub foreground: Rgba8,
    /// Effective opaque background color evaluated.
    pub background: Rgba8,
    /// Computed WCAG 2.1 contrast ratio in `[1.0, 21.0]`.
    pub ratio: f64,
    /// Minimum required contrast ratio (`4.5` for WCAG AA normal text).
    pub required_ratio: f64,
    /// Classified WCAG 2.1 conformance tier.
    pub level: WcagLevel,
    /// `true` when `ratio >= required_ratio`.
    pub passed: bool,
}

/// Complete WCAG 2.1 AA audit report for a [`ResolvedTheme`].
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct WcagAuditReport {
    /// Audited flavour identifier.
    pub flavour_id: FlavourId,
    /// Audited resolved color mode.
    pub color_mode: ResolvedColorMode,
    /// Whether Windows High Contrast mode was active during the audit.
    pub high_contrast: bool,
    /// Whether Transparency OFF / Eco fallback was active during the audit.
    pub eco_transparency_fallback: bool,
    /// Individual contrast check results.
    pub checks: Vec<ContrastCheckEntry>,
}

impl WcagAuditReport {
    /// Returns `true` if every evaluated color pair satisfies its required contrast ratio.
    #[must_use]
    pub fn is_compliant(&self) -> bool {
        self.checks.iter().all(|c| c.passed)
    }

    /// Returns all failing contrast check entries.
    #[must_use]
    pub fn violations(&self) -> Vec<&ContrastCheckEntry> {
        self.checks.iter().filter(|c| !c.passed).collect()
    }

    /// Returns the lowest contrast ratio observed across all evaluated pairs.
    #[must_use]
    pub fn min_ratio(&self) -> f64 {
        self.checks
            .iter()
            .map(|c| c.ratio)
            .fold(f64::INFINITY, f64::min)
    }

    /// Converts this report into `Ok(self)` if compliant, or
    /// `Err(FlavourError::WcagContrastFailed)` listing the violation count.
    pub fn into_result(self) -> FlavourResult<Self> {
        let violations = self.checks.iter().filter(|c| !c.passed).count();
        if violations == 0 {
            Ok(self)
        } else {
            Err(FlavourError::WcagContrastFailed { violations })
        }
    }
}

/// Audits all required foreground/background pairs on a [`ResolvedTheme`] against
/// WCAG 2.1 AA (`>= 4.5:1`).
///
/// For translucent flavours requiring an adaptive scrim (such as `Glass`), also
/// audits worst-case legibility of `text_primary` and `text_secondary` over
/// `palette.scrim` composited above both pure-white (`#FFFFFF`) and pure-black
/// (`#000000`) wallpapers.
#[must_use]
pub fn audit_resolved_theme(theme: &ResolvedTheme) -> WcagAuditReport {
    let surface_bg = theme.effective_surface_background();
    let elevated_bg = theme
        .palette
        .surface_elevated
        .blend_over(surface_bg)
        .with_alpha(255);
    let accent_bg = theme.palette.accent.with_alpha(255);

    let mut checks = vec![
        check_pair(
            ContrastCheckKind::PrimaryTextOnSurface,
            theme.palette.text_primary,
            surface_bg,
            WCAG_AA_NORMAL_TEXT,
        ),
        check_pair(
            ContrastCheckKind::SecondaryTextOnSurface,
            theme.palette.text_secondary,
            surface_bg,
            WCAG_AA_NORMAL_TEXT,
        ),
        check_pair(
            ContrastCheckKind::PrimaryTextOnElevatedSurface,
            theme.palette.text_primary,
            elevated_bg,
            WCAG_AA_NORMAL_TEXT,
        ),
        check_pair(
            ContrastCheckKind::SecondaryTextOnElevatedSurface,
            theme.palette.text_secondary,
            elevated_bg,
            WCAG_AA_NORMAL_TEXT,
        ),
        check_pair(
            ContrastCheckKind::AccentTextOnAccent,
            theme.palette.accent_text,
            accent_bg,
            WCAG_AA_NORMAL_TEXT,
        ),
    ];

    if theme.requires_adaptive_scrim() {
        let scrim_on_white = theme.palette.scrim.blend_over(Rgba8::WHITE).with_alpha(255);
        let scrim_on_black = theme.palette.scrim.blend_over(Rgba8::BLACK).with_alpha(255);

        checks.push(check_pair(
            ContrastCheckKind::PrimaryTextOnScrimOverWhiteWallpaper,
            theme.palette.text_primary,
            scrim_on_white,
            WCAG_AA_NORMAL_TEXT,
        ));
        checks.push(check_pair(
            ContrastCheckKind::SecondaryTextOnScrimOverWhiteWallpaper,
            theme.palette.text_secondary,
            scrim_on_white,
            WCAG_AA_NORMAL_TEXT,
        ));
        checks.push(check_pair(
            ContrastCheckKind::PrimaryTextOnScrimOverBlackWallpaper,
            theme.palette.text_primary,
            scrim_on_black,
            WCAG_AA_NORMAL_TEXT,
        ));
        checks.push(check_pair(
            ContrastCheckKind::SecondaryTextOnScrimOverBlackWallpaper,
            theme.palette.text_secondary,
            scrim_on_black,
            WCAG_AA_NORMAL_TEXT,
        ));
    }

    WcagAuditReport {
        flavour_id: theme.flavour_id.clone(),
        color_mode: theme.color_mode,
        high_contrast: theme.accessibility.high_contrast,
        eco_transparency_fallback: theme.accessibility.eco_transparency_fallback,
        checks,
    }
}

/// Validates a [`ResolvedTheme`] against WCAG 2.1 AA (`>= 4.5:1`), returning an
/// error if any semantic text/surface pair fails.
pub fn validate_resolved_theme(theme: &ResolvedTheme) -> FlavourResult<WcagAuditReport> {
    audit_resolved_theme(theme).into_result()
}

/// Audits a [`FlavourManifest`] across the full standard mode matrix:
/// Dark, Light, Eco/Transparency-OFF Dark, Eco/Transparency-OFF Light,
/// and OS High-Contrast Dark.
#[must_use]
pub fn audit_manifest_matrix(manifest: &FlavourManifest) -> Vec<WcagAuditReport> {
    let empty = ThemeOverrides::default();
    let scenarios = [
        OsAppearanceState {
            color_mode: ResolvedColorMode::Dark,
            ..OsAppearanceState::default()
        },
        OsAppearanceState {
            color_mode: ResolvedColorMode::Light,
            ..OsAppearanceState::default()
        },
        OsAppearanceState {
            color_mode: ResolvedColorMode::Dark,
            transparency_enabled: false,
            ..OsAppearanceState::default()
        },
        OsAppearanceState {
            color_mode: ResolvedColorMode::Light,
            transparency_enabled: false,
            ..OsAppearanceState::default()
        },
        OsAppearanceState {
            color_mode: ResolvedColorMode::Dark,
            high_contrast: true,
            high_contrast_palette: Some(HighContrastPalette::default()),
            ..OsAppearanceState::default()
        },
    ];

    scenarios
        .iter()
        .map(|os| {
            let resolved = resolve_manifest(
                manifest,
                ColorMode::Auto,
                AccentSource::FlavourNative,
                os,
                &empty,
                &empty,
            );
            audit_resolved_theme(&resolved)
        })
        .collect()
}

fn check_pair(
    kind: ContrastCheckKind,
    foreground: Rgba8,
    background: Rgba8,
    required_ratio: f64,
) -> ContrastCheckEntry {
    let ratio = contrast_ratio(foreground, background);
    let level = evaluate_wcag(foreground, background);
    ContrastCheckEntry {
        kind,
        foreground,
        background,
        ratio,
        required_ratio,
        level,
        passed: ratio >= required_ratio,
    }
}
