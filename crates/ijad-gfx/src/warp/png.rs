//! Pure-Rust deterministic PNG encoder/decoder and golden image diffing
//! (`TECHNICAL_DESIGN.md` Section 4.4 & Section 9.3).
//!
//! Uses zero external C libraries: writes standard RFC 2083 8-bit RGBA PNGs
//! with RFC 1950 zlib stored blocks (`IHDR` + `IDAT` + `IEND`), verifiable by
//! any standard image viewer, and computes deterministic BLAKE3 hashes plus
//! bounded per-channel diffs across `x64` and `ARM64` Direct2D WARP outputs.

use std::fs;
use std::path::Path;

use crate::cache::checked_bgra_byte_len;
use crate::error::{GfxError, GfxResult};

const PNG_SIGNATURE: [u8; 8] = [137, 80, 78, 71, 13, 10, 26, 10];
const MAX_ZLIB_STORED_BLOCK: usize = 65_535;

/// Decoded or rendered RGBA8 image buffer used by headless WARP golden tests.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RgbaImage {
    width: u32,
    height: u32,
    rgba: Vec<u8>,
}

impl RgbaImage {
    /// Creates an [`RgbaImage`] from tightly packed, top-down straight RGBA8 bytes.
    pub fn from_rgba(width: u32, height: u32, rgba: Vec<u8>) -> GfxResult<Self> {
        let expected = checked_bgra_byte_len(width, height)?;
        if rgba.len() != expected {
            return Err(GfxError::Png {
                reason: format!(
                    "expected {expected} RGBA bytes for {width}x{height}, got {}",
                    rgba.len()
                ),
            });
        }
        Ok(Self {
            width,
            height,
            rgba,
        })
    }

    /// Converts tightly packed, top-down 32-bit premultiplied BGRA pixels
    /// (returned by Direct2D `RenderTarget::read_pixels`) into straight RGBA8.
    pub fn from_premultiplied_bgra(width: u32, height: u32, bgra: &[u8]) -> GfxResult<Self> {
        let expected = checked_bgra_byte_len(width, height)?;
        if bgra.len() != expected {
            return Err(GfxError::Png {
                reason: format!(
                    "expected {expected} BGRA bytes for {width}x{height}, got {}",
                    bgra.len()
                ),
            });
        }

        let mut rgba = vec![0u8; expected];
        for (src, dst) in bgra
            .as_chunks::<4>()
            .0
            .iter()
            .zip(rgba.as_chunks_mut::<4>().0.iter_mut())
        {
            let b = src[0];
            let g = src[1];
            let r = src[2];
            let a = src[3];
            if a == 0 {
                *dst = [0, 0, 0, 0];
            } else if a == 255 {
                *dst = [r, g, b, 255];
            } else {
                let a16 = u16::from(a);
                let unpremul =
                    |c: u8| -> u8 { ((u16::from(c) * 255 + (a16 / 2)) / a16).min(255) as u8 };
                *dst = [unpremul(r), unpremul(g), unpremul(b), a];
            }
        }
        Ok(Self {
            width,
            height,
            rgba,
        })
    }

    /// Image width in pixels.
    #[must_use]
    pub const fn width(&self) -> u32 {
        self.width
    }

    /// Image height in pixels.
    #[must_use]
    pub const fn height(&self) -> u32 {
        self.height
    }

    /// Tightly packed, top-down RGBA8 bytes (`width * height * 4`).
    #[must_use]
    pub fn rgba_bytes(&self) -> &[u8] {
        &self.rgba
    }

    /// Returns the RGBA8 pixel at `(x, y)` if in bounds.
    #[must_use]
    pub fn pixel(&self, x: u32, y: u32) -> Option<[u8; 4]> {
        if x >= self.width || y >= self.height {
            return None;
        }
        let idx = ((y as usize) * (self.width as usize) + (x as usize)) * 4;
        Some([
            self.rgba[idx],
            self.rgba[idx + 1],
            self.rgba[idx + 2],
            self.rgba[idx + 3],
        ])
    }

    /// Counts how many pixels have non-zero alpha (`a > 0`).
    #[must_use]
    pub fn visible_pixel_count(&self) -> usize {
        self.rgba
            .as_chunks::<4>()
            .0
            .iter()
            .filter(|px| px[3] > 0)
            .count()
    }

    /// Computes a deterministic BLAKE3 hex digest over dimensions + RGBA pixels.
    #[must_use]
    pub fn blake3_hex(&self) -> String {
        let mut hasher = blake3::Hasher::new();
        hasher.update(&self.width.to_le_bytes());
        hasher.update(&self.height.to_le_bytes());
        hasher.update(&self.rgba);
        hasher.finalize().to_hex().to_string()
    }

    /// Encodes this image as a standard RFC 2083 RGBA8 PNG byte vector.
    pub fn encode_png(&self) -> GfxResult<Vec<u8>> {
        encode_rgba_png(self.width, self.height, &self.rgba)
    }

    /// Decodes an RGBA8 PNG previously encoded with stored zlib blocks.
    pub fn decode_png(bytes: &[u8]) -> GfxResult<Self> {
        decode_rgba_png(bytes)
    }

    /// Writes this image to `path` as a PNG file.
    pub fn write_png(&self, path: &Path) -> GfxResult<()> {
        let encoded = self.encode_png()?;
        fs::write(path, encoded)?;
        Ok(())
    }

    /// Reads and decodes a PNG file from `path`.
    pub fn read_png(path: &Path) -> GfxResult<Self> {
        let bytes = fs::read(path)?;
        Self::decode_png(&bytes)
    }
}

/// Comparison result between an actual rendered frame and an expected golden image.
#[derive(Debug, Clone, PartialEq)]
pub struct GoldenDiffReport {
    /// Total number of pixels compared (`width * height`).
    pub total_pixels: usize,
    /// Number of pixels where at least one RGBA channel differed by `> 0`.
    pub differing_pixels: usize,
    /// Number of pixels exceeding `tolerance` on at least one RGBA channel.
    pub pixels_over_tolerance: usize,
    /// Maximum absolute per-channel difference observed (`0..=255`).
    pub max_channel_delta: u8,
    /// Mean absolute per-channel difference across all channels (`0.0..=255.0`).
    pub mean_channel_delta: f64,
    /// BLAKE3 hex digest of the actual rendered image.
    pub actual_hash: String,
    /// BLAKE3 hex digest of the reference golden image.
    pub expected_hash: String,
}

impl GoldenDiffReport {
    /// Returns `true` when zero pixels exceeded the comparison tolerance.
    #[must_use]
    pub const fn is_within_tolerance(&self) -> bool {
        self.pixels_over_tolerance == 0
    }

    /// Returns `true` when actual and expected images are pixel-for-pixel identical.
    #[must_use]
    pub const fn is_exact_match(&self) -> bool {
        self.differing_pixels == 0
    }
}

/// Compares `actual` and `expected` pixel-by-pixel using per-channel `tolerance`.
pub fn compare_golden_images(
    actual: &RgbaImage,
    expected: &RgbaImage,
    tolerance: u8,
) -> GfxResult<GoldenDiffReport> {
    if actual.width != expected.width || actual.height != expected.height {
        return Err(GfxError::Png {
            reason: format!(
                "golden image dimension mismatch: actual {}x{}, expected {}x{}",
                actual.width, actual.height, expected.width, expected.height
            ),
        });
    }

    let total_pixels = (actual.width as usize) * (actual.height as usize);
    let mut differing_pixels = 0usize;
    let mut pixels_over_tolerance = 0usize;
    let mut max_channel_delta = 0u8;
    let mut sum_delta = 0u64;

    for (a_px, e_px) in actual
        .rgba
        .as_chunks::<4>()
        .0
        .iter()
        .zip(expected.rgba.as_chunks::<4>().0.iter())
    {
        let mut px_diff = false;
        let mut px_over = false;
        for c in 0..4 {
            let delta = a_px[c].abs_diff(e_px[c]);
            if delta > 0 {
                px_diff = true;
            }
            if delta > tolerance {
                px_over = true;
            }
            if delta > max_channel_delta {
                max_channel_delta = delta;
            }
            sum_delta = sum_delta.saturating_add(u64::from(delta));
        }
        if px_diff {
            differing_pixels += 1;
        }
        if px_over {
            pixels_over_tolerance += 1;
        }
    }

    let channel_count = (total_pixels * 4).max(1) as f64;
    Ok(GoldenDiffReport {
        total_pixels,
        differing_pixels,
        pixels_over_tolerance,
        max_channel_delta,
        mean_channel_delta: sum_delta as f64 / channel_count,
        actual_hash: actual.blake3_hex(),
        expected_hash: expected.blake3_hex(),
    })
}

/// Encodes tightly packed RGBA8 pixels into a valid standard PNG byte stream
/// using filter type `0` (None) and RFC 1950 zlib stored blocks.
pub fn encode_rgba_png(width: u32, height: u32, rgba: &[u8]) -> GfxResult<Vec<u8>> {
    let expected = checked_bgra_byte_len(width, height)?;
    if rgba.len() != expected {
        return Err(GfxError::Png {
            reason: format!(
                "expected {expected} RGBA bytes for {width}x{height}, got {}",
                rgba.len()
            ),
        });
    }

    let row_bytes = (width as usize) * 4;
    let raw_len = (row_bytes + 1)
        .checked_mul(height as usize)
        .ok_or(GfxError::InvalidDimension { width, height })?;
    let mut raw_scanlines = Vec::with_capacity(raw_len);
    for row in rgba.chunks_exact(row_bytes) {
        raw_scanlines.push(0u8); // Filter type 0 (None)
        raw_scanlines.extend_from_slice(row);
    }

    // Build RFC 1950 zlib stream with uncompressed deflate blocks.
    let block_count = raw_scanlines.len().div_ceil(MAX_ZLIB_STORED_BLOCK).max(1);
    let mut zlib = Vec::with_capacity(2 + raw_scanlines.len() + block_count * 5 + 4);
    zlib.push(0x78); // CMF: deflate, 32K window
    zlib.push(0x01); // FLG: no preset dict, FCHECK satisfies (0x7801 % 31 == 0)

    let mut offset = 0usize;
    while offset < raw_scanlines.len() {
        let end = (offset + MAX_ZLIB_STORED_BLOCK).min(raw_scanlines.len());
        let is_final = end == raw_scanlines.len();
        let len = (end - offset) as u16;
        let nlen = !len;
        zlib.push(u8::from(is_final));
        zlib.extend_from_slice(&len.to_le_bytes());
        zlib.extend_from_slice(&nlen.to_le_bytes());
        zlib.extend_from_slice(&raw_scanlines[offset..end]);
        offset = end;
    }

    let checksum = adler32(&raw_scanlines);
    zlib.extend_from_slice(&checksum.to_be_bytes());

    let mut png = Vec::with_capacity(8 + 25 + 12 + zlib.len() + 12);
    png.extend_from_slice(&PNG_SIGNATURE);

    let mut ihdr = [0u8; 13];
    ihdr[0..4].copy_from_slice(&width.to_be_bytes());
    ihdr[4..8].copy_from_slice(&height.to_be_bytes());
    ihdr[8] = 8; // Bit depth 8
    ihdr[9] = 6; // Color type 6 (RGBA)
    ihdr[10] = 0; // Compression 0 (deflate)
    ihdr[11] = 0; // Filter 0 (adaptive)
    ihdr[12] = 0; // Interlace 0 (none)
    write_png_chunk(&mut png, *b"IHDR", &ihdr);
    write_png_chunk(&mut png, *b"IDAT", &zlib);
    write_png_chunk(&mut png, *b"IEND", &[]);
    Ok(png)
}

/// Decodes an RGBA8 PNG encoded with stored zlib blocks (`encode_rgba_png`).
pub fn decode_rgba_png(bytes: &[u8]) -> GfxResult<RgbaImage> {
    if bytes.len() < PNG_SIGNATURE.len() || bytes[..8] != PNG_SIGNATURE {
        return Err(GfxError::Png {
            reason: "invalid PNG signature".to_owned(),
        });
    }

    let mut cursor = 8usize;
    let mut width = None;
    let mut height = None;
    let mut idat = Vec::new();
    let mut saw_iend = false;

    while cursor < bytes.len() {
        if bytes.len() - cursor < 12 {
            return Err(GfxError::Png {
                reason: "truncated PNG chunk header".to_owned(),
            });
        }
        let len = u32::from_be_bytes([
            bytes[cursor],
            bytes[cursor + 1],
            bytes[cursor + 2],
            bytes[cursor + 3],
        ]) as usize;
        let chunk_type = &bytes[cursor + 4..cursor + 8];
        let data_start = cursor + 8;
        let data_end = data_start.checked_add(len).ok_or_else(|| GfxError::Png {
            reason: "PNG chunk length overflow".to_owned(),
        })?;
        let crc_end = data_end.checked_add(4).ok_or_else(|| GfxError::Png {
            reason: "PNG chunk CRC overflow".to_owned(),
        })?;
        if crc_end > bytes.len() {
            return Err(GfxError::Png {
                reason: "truncated PNG chunk payload".to_owned(),
            });
        }

        let expected_crc = u32::from_be_bytes([
            bytes[data_end],
            bytes[data_end + 1],
            bytes[data_end + 2],
            bytes[data_end + 3],
        ]);
        let computed_crc = crc32(&bytes[cursor + 4..data_end]);
        if expected_crc != computed_crc {
            return Err(GfxError::Png {
                reason: "PNG chunk CRC mismatch".to_owned(),
            });
        }

        let payload = &bytes[data_start..data_end];
        match chunk_type {
            b"IHDR" => {
                if payload.len() != 13 {
                    return Err(GfxError::Png {
                        reason: "IHDR chunk must be 13 bytes".to_owned(),
                    });
                }
                let w = u32::from_be_bytes([payload[0], payload[1], payload[2], payload[3]]);
                let h = u32::from_be_bytes([payload[4], payload[5], payload[6], payload[7]]);
                if payload[8] != 8 || payload[9] != 6 || payload[10] != 0 || payload[12] != 0 {
                    return Err(GfxError::Png {
                        reason: "unsupported PNG format (expected non-interlaced 8-bit RGBA)"
                            .to_owned(),
                    });
                }
                width = Some(w);
                height = Some(h);
            }
            b"IDAT" => idat.extend_from_slice(payload),
            b"IEND" => {
                saw_iend = true;
                break;
            }
            _ => {}
        }
        cursor = crc_end;
    }

    if !saw_iend {
        return Err(GfxError::Png {
            reason: "missing IEND chunk".to_owned(),
        });
    }
    let width = width.ok_or_else(|| GfxError::Png {
        reason: "missing IHDR chunk".to_owned(),
    })?;
    let height = height.ok_or_else(|| GfxError::Png {
        reason: "missing IHDR height".to_owned(),
    })?;
    let expected_rgba = checked_bgra_byte_len(width, height)?;

    if idat.len() < 6 {
        return Err(GfxError::Png {
            reason: "truncated zlib stream in IDAT".to_owned(),
        });
    }
    let cmf = u16::from(idat[0]);
    let flg = u16::from(idat[1]);
    if (idat[0] & 0x0F) != 8 || ((cmf << 8) | flg) % 31 != 0 || (idat[1] & 0x20) != 0 {
        return Err(GfxError::Png {
            reason: "invalid zlib header".to_owned(),
        });
    }

    let mut pos = 2usize;
    let body_end = idat.len() - 4;
    let mut raw_scanlines = Vec::new();
    let mut finished = false;

    while pos < body_end {
        let header = idat[pos];
        pos += 1;
        let is_final = (header & 0x01) != 0;
        let btype = (header >> 1) & 0x03;
        if btype != 0 {
            return Err(GfxError::Png {
                reason: "only stored-block PNGs are supported by internal decoder".to_owned(),
            });
        }
        if body_end - pos < 4 {
            return Err(GfxError::Png {
                reason: "truncated stored deflate block header".to_owned(),
            });
        }
        let len = u16::from_le_bytes([idat[pos], idat[pos + 1]]);
        let nlen = u16::from_le_bytes([idat[pos + 2], idat[pos + 3]]);
        pos += 4;
        if len != !nlen {
            return Err(GfxError::Png {
                reason: "corrupted deflate stored block length complement".to_owned(),
            });
        }
        let block_len = usize::from(len);
        if body_end - pos < block_len {
            return Err(GfxError::Png {
                reason: "truncated deflate stored block payload".to_owned(),
            });
        }
        raw_scanlines.extend_from_slice(&idat[pos..pos + block_len]);
        pos += block_len;
        if is_final {
            finished = true;
            break;
        }
    }

    if !finished {
        return Err(GfxError::Png {
            reason: "missing final deflate block".to_owned(),
        });
    }

    let expected_adler = u32::from_be_bytes([
        idat[body_end],
        idat[body_end + 1],
        idat[body_end + 2],
        idat[body_end + 3],
    ]);
    if adler32(&raw_scanlines) != expected_adler {
        return Err(GfxError::Png {
            reason: "zlib Adler-32 checksum mismatch".to_owned(),
        });
    }

    let row_bytes = (width as usize) * 4;
    let expected_raw = (row_bytes + 1) * (height as usize);
    if raw_scanlines.len() != expected_raw {
        return Err(GfxError::Png {
            reason: format!(
                "scanline byte count mismatch: expected {expected_raw}, got {}",
                raw_scanlines.len()
            ),
        });
    }

    let mut rgba = Vec::with_capacity(expected_rgba);
    for scanline in raw_scanlines.chunks_exact(row_bytes + 1) {
        if scanline[0] != 0 {
            return Err(GfxError::Png {
                reason: format!("unsupported PNG scanline filter {}", scanline[0]),
            });
        }
        rgba.extend_from_slice(&scanline[1..]);
    }

    RgbaImage::from_rgba(width, height, rgba)
}

fn write_png_chunk(out: &mut Vec<u8>, chunk_type: [u8; 4], data: &[u8]) {
    let len = data.len() as u32;
    out.extend_from_slice(&len.to_be_bytes());
    let crc_start = out.len();
    out.extend_from_slice(&chunk_type);
    out.extend_from_slice(data);
    let crc = crc32(&out[crc_start..]);
    out.extend_from_slice(&crc.to_be_bytes());
}

fn crc32(data: &[u8]) -> u32 {
    let mut crc = 0xFFFF_FFFFu32;
    for &byte in data {
        crc ^= u32::from(byte);
        for _ in 0..8 {
            if (crc & 1) != 0 {
                crc = (crc >> 1) ^ 0xEDB8_8320;
            } else {
                crc >>= 1;
            }
        }
    }
    !crc
}

fn adler32(data: &[u8]) -> u32 {
    const MOD_ADLER: u32 = 65_521;
    let mut a = 1u32;
    let mut b = 0u32;
    for &byte in data {
        a = (a + u32::from(byte)) % MOD_ADLER;
        b = (b + a) % MOD_ADLER;
    }
    (b << 16) | a
}
