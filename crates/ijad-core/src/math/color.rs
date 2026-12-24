//! sRGB color primitives, hex parsing/formatting, Porter-Duff alpha compositing,
//! and WCAG 2.1 relative luminance & contrast ratio math.

use std::fmt;
use std::str::FromStr;

use serde::{Deserialize, Serialize};

use crate::domain::error::{CoreError, CoreResult};

/// WCAG 2.1 AA minimum contrast ratio for normal body text (`4.5:1`).
pub const WCAG_AA_NORMAL_TEXT: f64 = 4.5;

/// WCAG 2.1 AA minimum contrast ratio for large text and UI components (`3.0:1`).
pub const WCAG_AA_LARGE_TEXT: f64 = 3.0;

/// WCAG 2.1 AAA enhanced contrast ratio for normal text (`7.0:1`).
pub const WCAG_AAA_NORMAL_TEXT: f64 = 7.0;

/// Straight (non-premultiplied) 8-bit sRGB + Alpha color (`#RRGGBBAA`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Rgba8 {
    /// Red channel (`0..=255`).
    pub r: u8,
    /// Green channel (`0..=255`).
    pub g: u8,
    /// Blue channel (`0..=255`).
    pub b: u8,
    /// Alpha channel (`0` = transparent, `255` = opaque).
    pub a: u8,
}

impl Rgba8 {
    /// Opaque pure black (`#000000FF`).
    pub const BLACK: Self = Self::rgb(0, 0, 0);
    /// Opaque pure white (`#FFFFFFFF`).
    pub const WHITE: Self = Self::rgb(255, 255, 255);
    /// Fully transparent black (`#00000000`).
    pub const TRANSPARENT: Self = Self::rgba(0, 0, 0, 0);

    /// Creates an opaque RGB color (`a = 255`).
    #[must_use]
    pub const fn rgb(r: u8, g: u8, b: u8) -> Self {
        Self { r, g, b, a: 255 }
    }

    /// Creates an RGBA color with explicit alpha.
    #[must_use]
    pub const fn rgba(r: u8, g: u8, b: u8, a: u8) -> Self {
        Self { r, g, b, a }
    }

    /// Parses `#RGB`, `#RGBA`, `#RRGGBB`, or `#RRGGBBAA` (leading `#` optional).
    pub fn from_hex(input: &str) -> CoreResult<Self> {
        let trimmed = input.trim();
        let hex = trimmed.strip_prefix('#').unwrap_or(trimmed);
        let bytes = hex.as_bytes();

        match bytes.len() {
            3 => {
                let r = parse_nibble(bytes[0], input)?;
                let g = parse_nibble(bytes[1], input)?;
                let b = parse_nibble(bytes[2], input)?;
                Ok(Self::rgb((r << 4) | r, (g << 4) | g, (b << 4) | b))
            }
            4 => {
                let r = parse_nibble(bytes[0], input)?;
                let g = parse_nibble(bytes[1], input)?;
                let b = parse_nibble(bytes[2], input)?;
                let a = parse_nibble(bytes[3], input)?;
                Ok(Self::rgba(
                    (r << 4) | r,
                    (g << 4) | g,
                    (b << 4) | b,
                    (a << 4) | a,
                ))
            }
            6 => {
                let r = parse_hex_byte(bytes[0], bytes[1], input)?;
                let g = parse_hex_byte(bytes[2], bytes[3], input)?;
                let b = parse_hex_byte(bytes[4], bytes[5], input)?;
                Ok(Self::rgb(r, g, b))
            }
            8 => {
                let r = parse_hex_byte(bytes[0], bytes[1], input)?;
                let g = parse_hex_byte(bytes[2], bytes[3], input)?;
                let b = parse_hex_byte(bytes[4], bytes[5], input)?;
                let a = parse_hex_byte(bytes[6], bytes[7], input)?;
                Ok(Self::rgba(r, g, b, a))
            }
            _ => Err(CoreError::InvalidColor(format!(
                "expected 3, 4, 6, or 8 hex digits in `{input}`"
            ))),
        }
    }

    /// Formats as `#RRGGBB` uppercase hex (ignoring alpha).
    #[must_use]
    pub fn to_hex_rgb(self) -> String {
        format!("#{:02X}{:02X}{:02X}", self.r, self.g, self.b)
    }

    /// Formats as `#RRGGBBAA` uppercase hex.
    #[must_use]
    pub fn to_hex_rgba(self) -> String {
        format!("#{:02X}{:02X}{:02X}{:02X}", self.r, self.g, self.b, self.a)
    }

    /// Returns a copy with alpha replaced by `alpha`.
    #[must_use]
    pub const fn with_alpha(self, alpha: u8) -> Self {
        Self { a: alpha, ..self }
    }

    /// Returns normalized floating-point channels `[r, g, b, a]` in `0.0..=1.0`.
    #[must_use]
    pub fn to_f32_array(self) -> [f32; 4] {
        [
            f32::from(self.r) / 255.0,
            f32::from(self.g) / 255.0,
            f32::from(self.b) / 255.0,
            f32::from(self.a) / 255.0,
        ]
    }

    /// Composites `self` over `background` using standard Porter-Duff source-over
    /// alpha blending in sRGB space.
    #[must_use]
    pub fn blend_over(self, background: Self) -> Self {
        if self.a == 255 {
            return self;
        }
        if self.a == 0 {
            return background;
        }

        let sa = f64::from(self.a) / 255.0;
        let da = f64::from(background.a) / 255.0;
        let out_a = sa + da * (1.0 - sa);

        if out_a <= 0.0 {
            return Self::TRANSPARENT;
        }

        let blend_channel = |sc: u8, dc: u8| -> u8 {
            let num = f64::from(sc) * sa + f64::from(dc) * da * (1.0 - sa);
            (num / out_a).round().clamp(0.0, 255.0) as u8
        };

        Self {
            r: blend_channel(self.r, background.r),
            g: blend_channel(self.g, background.g),
            b: blend_channel(self.b, background.b),
            a: (out_a * 255.0).round().clamp(0.0, 255.0) as u8,
        }
    }
}

impl fmt::Display for Rgba8 {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.a == 255 {
            write!(f, "#{:02X}{:02X}{:02X}", self.r, self.g, self.b)
        } else {
            write!(
                f,
                "#{:02X}{:02X}{:02X}{:02X}",
                self.r, self.g, self.b, self.a
            )
        }
    }
}

impl FromStr for Rgba8 {
    type Err = CoreError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        Self::from_hex(s)
    }
}

/// WCAG 2.1 contrast conformance tier.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WcagLevel {
    /// Contrast ratio < `3.0:1`.
    Fail,
    /// Contrast ratio `>= 3.0:1` and `< 4.5:1` (passes AA large text & UI components).
    AaLarge,
    /// Contrast ratio `>= 4.5:1` and `< 7.0:1` (passes AA normal text).
    AaNormal,
    /// Contrast ratio `>= 7.0:1` (passes AAA enhanced contrast).
    AaaNormal,
}

/// Computes the WCAG 2.1 relative luminance `L` in `[0.0, 1.0]` of the RGB
/// channels of `color` using the IEC 61966-2-1 sRGB linearization threshold
/// (`0.04045`).
#[must_use]
pub fn relative_luminance(color: Rgba8) -> f64 {
    let r = srgb_channel_to_linear(color.r);
    let g = srgb_channel_to_linear(color.g);
    let b = srgb_channel_to_linear(color.b);
    0.2126 * r + 0.7152 * g + 0.0722 * b
}

/// Computes the WCAG 2.1 contrast ratio in `[1.0, 21.0]` between `foreground`
/// and `background`.
///
/// If `foreground` is translucent (`a < 255`), it is first alpha-composited
/// over an opaque `background` via [`Rgba8::blend_over`].
#[must_use]
pub fn contrast_ratio(foreground: Rgba8, background: Rgba8) -> f64 {
    let opaque_bg = background.with_alpha(255);
    let effective_fg = if foreground.a < 255 {
        foreground.blend_over(opaque_bg)
    } else {
        foreground
    };

    let l1 = relative_luminance(effective_fg);
    let l2 = relative_luminance(opaque_bg);
    let (lighter, darker) = if l1 >= l2 { (l1, l2) } else { (l2, l1) };
    (lighter + 0.05) / (darker + 0.05)
}

/// Returns `true` if `contrast_ratio(foreground, background) >= 4.5`.
#[must_use]
pub fn meets_wcag_aa_normal(foreground: Rgba8, background: Rgba8) -> bool {
    contrast_ratio(foreground, background) >= WCAG_AA_NORMAL_TEXT
}

/// Returns `true` if `contrast_ratio(foreground, background) >= 3.0`.
#[must_use]
pub fn meets_wcag_aa_large(foreground: Rgba8, background: Rgba8) -> bool {
    contrast_ratio(foreground, background) >= WCAG_AA_LARGE_TEXT
}

/// Returns `true` if `contrast_ratio(foreground, background) >= 7.0`.
#[must_use]
pub fn meets_wcag_aaa_normal(foreground: Rgba8, background: Rgba8) -> bool {
    contrast_ratio(foreground, background) >= WCAG_AAA_NORMAL_TEXT
}

/// Classifies the WCAG 2.1 conformance tier for `foreground` on `background`.
#[must_use]
pub fn evaluate_wcag(foreground: Rgba8, background: Rgba8) -> WcagLevel {
    let ratio = contrast_ratio(foreground, background);
    if ratio >= WCAG_AAA_NORMAL_TEXT {
        WcagLevel::AaaNormal
    } else if ratio >= WCAG_AA_NORMAL_TEXT {
        WcagLevel::AaNormal
    } else if ratio >= WCAG_AA_LARGE_TEXT {
        WcagLevel::AaLarge
    } else {
        WcagLevel::Fail
    }
}

/// Selects whichever of `light_candidate` or `dark_candidate` yields higher
/// WCAG 2.1 contrast against `background`.
#[must_use]
pub fn best_contrasting_text(
    background: Rgba8,
    light_candidate: Rgba8,
    dark_candidate: Rgba8,
) -> Rgba8 {
    let light_cr = contrast_ratio(light_candidate, background);
    let dark_cr = contrast_ratio(dark_candidate, background);
    if light_cr >= dark_cr {
        light_candidate
    } else {
        dark_candidate
    }
}

fn srgb_channel_to_linear(channel: u8) -> f64 {
    let c = f64::from(channel) / 255.0;
    if c <= 0.04045 {
        c / 12.92
    } else {
        ((c + 0.055) / 1.055).powf(2.4)
    }
}

fn parse_nibble(byte: u8, original: &str) -> CoreResult<u8> {
    match byte {
        b'0'..=b'9' => Ok(byte - b'0'),
        b'a'..=b'f' => Ok(byte - b'a' + 10),
        b'A'..=b'F' => Ok(byte - b'A' + 10),
        _ => Err(CoreError::InvalidColor(format!(
            "invalid hex digit `{}` in `{original}`",
            byte as char
        ))),
    }
}

fn parse_hex_byte(hi: u8, lo: u8, original: &str) -> CoreResult<u8> {
    let h = parse_nibble(hi, original)?;
    let l = parse_nibble(lo, original)?;
    Ok((h << 4) | l)
}
