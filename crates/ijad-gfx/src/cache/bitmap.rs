//! Two-tier LRU icon & image bitmap cache (`RESEARCH.md` Topic 38,
//! `TECHNICAL_DESIGN.md` Section 4.2):
//!
//! - **Tier 1 ([`CpuBitmapCache`]):** Cross-platform CPU RAM LRU storing decoded
//!   32-bit premultiplied BGRA pixel buffers across DPIs (default 256 entries / 16 MiB).
//!   Survives GPU device loss intact so textures re-upload without hitting disk or
//!   Shell icon extraction again.
//! - **Tier 2 ([`GpuBitmapCache`]):** GPU VRAM texture LRU tagged with
//!   [`GenerationId`] (default 128 entries / 32 MiB). Automatically purged on
//!   [`GenerationId`] bump after GPU device loss.

use std::sync::Arc;

use ijad_core::{DpiScale, Rgba8};

use crate::cache::lru::{BoundedLruCache, CacheStats};
use crate::device::GenerationId;
use crate::error::{GfxError, GfxResult};

/// Default Tier-1 CPU RAM cache maximum entry count (`RESEARCH.md` Topic 38).
pub const DEFAULT_CPU_CACHE_MAX_ENTRIES: usize = 256;
/// Default Tier-1 CPU RAM cache maximum memory budget (`16 MiB`).
pub const DEFAULT_CPU_CACHE_MAX_BYTES: usize = 16 * 1024 * 1024;

/// Default Tier-2 GPU VRAM cache maximum entry count.
pub const DEFAULT_GPU_CACHE_MAX_ENTRIES: usize = 128;
/// Default Tier-2 GPU VRAM cache maximum estimated VRAM budget (`32 MiB`).
pub const DEFAULT_GPU_CACHE_MAX_BYTES: usize = 32 * 1024 * 1024;

/// Stable lookup key uniquely identifying a decoded icon or image at a specific
/// pixel size and display DPI.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct BitmapCacheKey {
    /// Logical asset identifier (e.g., canonical path, AUMID, or built-in badge slug).
    pub id: String,
    /// Pixel width of the rasterized bitmap.
    pub width_px: u32,
    /// Pixel height of the rasterized bitmap.
    pub height_px: u32,
    /// Logical DPI at which the bitmap was extracted (`96`, `144`, `192`, ...).
    pub dpi: u32,
}

impl BitmapCacheKey {
    /// Creates a new bitmap cache key.
    #[must_use]
    pub fn new(id: impl Into<String>, width_px: u32, height_px: u32, dpi: DpiScale) -> Self {
        Self {
            id: id.into(),
            width_px,
            height_px,
            dpi: dpi.dpi(),
        }
    }
}

/// Validated, immutable 32-bit premultiplied BGRA bitmap stored in Tier-1 CPU RAM.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CpuBitmap {
    width_px: u32,
    height_px: u32,
    dpi: DpiScale,
    premultiplied_bgra: Arc<[u8]>,
}

impl CpuBitmap {
    /// Wraps tightly packed, top-down 32-bit premultiplied BGRA pixels.
    pub fn from_premultiplied_bgra(
        width_px: u32,
        height_px: u32,
        dpi: DpiScale,
        pixels: impl Into<Arc<[u8]>>,
    ) -> GfxResult<Self> {
        let expected = checked_bgra_byte_len(width_px, height_px)?;
        let data: Arc<[u8]> = pixels.into();
        if data.len() != expected {
            return Err(GfxError::BitmapFormat {
                reason: format!(
                    "expected {expected} BGRA bytes for {width_px}x{height_px}, got {}",
                    data.len()
                ),
            });
        }
        Ok(Self {
            width_px,
            height_px,
            dpi,
            premultiplied_bgra: data,
        })
    }

    /// Converts tightly packed, top-down 32-bit straight RGBA pixels into a
    /// premultiplied BGRA [`CpuBitmap`] ready for Direct2D `DXGI_FORMAT_B8G8R8A8_UNORM`.
    pub fn from_straight_rgba(
        width_px: u32,
        height_px: u32,
        dpi: DpiScale,
        rgba: &[u8],
    ) -> GfxResult<Self> {
        let expected = checked_bgra_byte_len(width_px, height_px)?;
        if rgba.len() != expected {
            return Err(GfxError::BitmapFormat {
                reason: format!(
                    "expected {expected} RGBA bytes for {width_px}x{height_px}, got {}",
                    rgba.len()
                ),
            });
        }
        let mut bgra = vec![0u8; expected];
        for (src, dst) in rgba
            .as_chunks::<4>()
            .0
            .iter()
            .zip(bgra.as_chunks_mut::<4>().0.iter_mut())
        {
            let a = u16::from(src[3]);
            let r = ((u16::from(src[0]) * a + 127) / 255) as u8;
            let g = ((u16::from(src[1]) * a + 127) / 255) as u8;
            let b = ((u16::from(src[2]) * a + 127) / 255) as u8;
            dst[0] = b;
            dst[1] = g;
            dst[2] = r;
            dst[3] = src[3];
        }
        Self::from_premultiplied_bgra(width_px, height_px, dpi, bgra)
    }

    /// Generates a solid premultiplied BGRA bitmap filled with `color` (useful
    /// for deterministic fixtures, placeholders, and golden visual cards).
    pub fn solid_color(
        width_px: u32,
        height_px: u32,
        dpi: DpiScale,
        color: Rgba8,
    ) -> GfxResult<Self> {
        let total = checked_bgra_byte_len(width_px, height_px)?;
        let a = u16::from(color.a);
        let pixel = [
            ((u16::from(color.b) * a + 127) / 255) as u8,
            ((u16::from(color.g) * a + 127) / 255) as u8,
            ((u16::from(color.r) * a + 127) / 255) as u8,
            color.a,
        ];
        let mut bgra = vec![0u8; total];
        for chunk in bgra.as_chunks_mut::<4>().0 {
            *chunk = pixel;
        }
        Self::from_premultiplied_bgra(width_px, height_px, dpi, bgra)
    }

    /// Bitmap width in physical pixels.
    #[must_use]
    pub const fn width_px(&self) -> u32 {
        self.width_px
    }

    /// Bitmap height in physical pixels.
    #[must_use]
    pub const fn height_px(&self) -> u32 {
        self.height_px
    }

    /// Logical DPI associated with this bitmap.
    #[must_use]
    pub const fn dpi(&self) -> DpiScale {
        self.dpi
    }

    /// Tightly packed, top-down 32-bit premultiplied BGRA pixel slice.
    #[must_use]
    pub fn premultiplied_bgra(&self) -> &[u8] {
        &self.premultiplied_bgra
    }

    /// Byte size of the pixel buffer (`width_px * height_px * 4`).
    #[must_use]
    pub fn byte_len(&self) -> usize {
        self.premultiplied_bgra.len()
    }
}

/// Validates non-zero dimensions and returns `width_px * height_px * 4` without overflow.
pub fn checked_bgra_byte_len(width_px: u32, height_px: u32) -> GfxResult<usize> {
    if width_px == 0 || height_px == 0 {
        return Err(GfxError::InvalidDimension {
            width: width_px,
            height: height_px,
        });
    }
    let pixels = (width_px as usize)
        .checked_mul(height_px as usize)
        .and_then(|n| n.checked_mul(4))
        .ok_or(GfxError::InvalidDimension {
            width: width_px,
            height: height_px,
        })?;
    Ok(pixels)
}

/// Tier-1 bounded CPU RAM LRU bitmap cache.
#[derive(Debug)]
pub struct CpuBitmapCache {
    inner: BoundedLruCache<BitmapCacheKey, CpuBitmap>,
}

impl Default for CpuBitmapCache {
    fn default() -> Self {
        Self::new(DEFAULT_CPU_CACHE_MAX_ENTRIES, DEFAULT_CPU_CACHE_MAX_BYTES)
    }
}

impl CpuBitmapCache {
    /// Creates a CPU bitmap cache with explicit entry and byte limits.
    #[must_use]
    pub fn new(max_entries: usize, max_bytes: usize) -> Self {
        Self {
            inner: BoundedLruCache::new(max_entries, max_bytes),
        }
    }

    /// Looks up a cached [`CpuBitmap`] and promotes it to most-recently-used.
    pub fn get(&mut self, key: &BitmapCacheKey) -> Option<&CpuBitmap> {
        self.inner.get(key)
    }

    /// Inserts or replaces a decoded [`CpuBitmap`] in the CPU cache.
    pub fn insert(&mut self, key: BitmapCacheKey, bitmap: CpuBitmap) -> bool {
        let bytes = bitmap.byte_len();
        self.inner.insert(key, bitmap, bytes)
    }

    /// Removes a specific entry from the CPU cache.
    pub fn remove(&mut self, key: &BitmapCacheKey) -> Option<CpuBitmap> {
        self.inner.remove(key)
    }

    /// Clears all cached CPU bitmaps, returning the purged count.
    pub fn clear(&mut self) -> usize {
        self.inner.clear()
    }

    /// Returns Tier-1 cache statistics.
    #[must_use]
    pub fn stats(&self) -> CacheStats {
        self.inner.stats()
    }
}

/// Generation-tagged GPU texture entry stored in [`GpuBitmapCache`].
#[derive(Debug, Clone)]
pub struct GpuBitmapEntry<T> {
    /// Platform GPU texture handle (e.g., `windows_canvas::Bitmap` on Windows).
    pub texture: T,
    /// GPU generation under which `texture` was created.
    pub generation: GenerationId,
    /// Estimated VRAM byte footprint (`width * height * 4`).
    pub byte_len: usize,
}

/// Tier-2 bounded GPU VRAM LRU texture cache tagged with [`GenerationId`].
///
/// Whenever the active GPU device recovers from device loss and advances its
/// [`GenerationId`], [`GpuBitmapCache::sync_generation`] purges all stale VRAM
/// entries in one pass.
#[derive(Debug)]
pub struct GpuBitmapCache<T> {
    active_generation: GenerationId,
    inner: BoundedLruCache<BitmapCacheKey, GpuBitmapEntry<T>>,
}

impl<T> Default for GpuBitmapCache<T> {
    fn default() -> Self {
        Self::new(
            GenerationId::INITIAL,
            DEFAULT_GPU_CACHE_MAX_ENTRIES,
            DEFAULT_GPU_CACHE_MAX_BYTES,
        )
    }
}

impl<T> GpuBitmapCache<T> {
    /// Creates a GPU texture cache bound to `initial_generation` with explicit budgets.
    #[must_use]
    pub fn new(initial_generation: GenerationId, max_entries: usize, max_bytes: usize) -> Self {
        Self {
            active_generation: initial_generation,
            inner: BoundedLruCache::new(max_entries, max_bytes),
        }
    }

    /// Returns the generation currently associated with cached VRAM textures.
    #[must_use]
    pub const fn active_generation(&self) -> GenerationId {
        self.active_generation
    }

    /// Synchronizes the cache to `generation`, purging all stale VRAM textures
    /// if `generation` differs from [`Self::active_generation`].
    ///
    /// Returns the number of stale GPU textures purged.
    pub fn sync_generation(&mut self, generation: GenerationId) -> usize {
        if self.active_generation == generation {
            return 0;
        }
        self.active_generation = generation;
        self.inner.clear()
    }

    /// Retrieves a GPU texture if present and tagged with `current_generation`.
    pub fn get(&mut self, key: &BitmapCacheKey, current_generation: GenerationId) -> Option<&T> {
        if self.active_generation != current_generation {
            let _ = self.sync_generation(current_generation);
            return None;
        }
        let entry = self.inner.get(key)?;
        if entry.generation != current_generation {
            return None;
        }
        Some(&entry.texture)
    }

    /// Inserts a newly uploaded GPU texture tagged with `generation`.
    pub fn insert(
        &mut self,
        key: BitmapCacheKey,
        texture: T,
        generation: GenerationId,
        byte_len: usize,
    ) -> bool {
        let _ = self.sync_generation(generation);
        self.inner.insert(
            key,
            GpuBitmapEntry {
                texture,
                generation,
                byte_len,
            },
            byte_len,
        )
    }

    /// Purges all VRAM textures without altering `active_generation`.
    pub fn clear(&mut self) -> usize {
        self.inner.clear()
    }

    /// Returns Tier-2 cache statistics.
    #[must_use]
    pub fn stats(&self) -> CacheStats {
        self.inner.stats()
    }
}

/// Combined Tier-1 (CPU RAM) + Tier-2 (GPU VRAM) bitmap cache coordinator.
#[derive(Debug)]
pub struct TwoTierBitmapCache<T> {
    cpu: CpuBitmapCache,
    gpu: GpuBitmapCache<T>,
}

impl<T> Default for TwoTierBitmapCache<T> {
    fn default() -> Self {
        Self {
            cpu: CpuBitmapCache::default(),
            gpu: GpuBitmapCache::default(),
        }
    }
}

impl<T> TwoTierBitmapCache<T> {
    /// Creates a two-tier cache with explicit Tier-1 and Tier-2 budgets.
    #[must_use]
    pub fn new(
        initial_generation: GenerationId,
        cpu_max_entries: usize,
        cpu_max_bytes: usize,
        gpu_max_entries: usize,
        gpu_max_bytes: usize,
    ) -> Self {
        Self {
            cpu: CpuBitmapCache::new(cpu_max_entries, cpu_max_bytes),
            gpu: GpuBitmapCache::new(initial_generation, gpu_max_entries, gpu_max_bytes),
        }
    }

    /// Inserts a decoded bitmap directly into Tier-1 CPU RAM cache.
    pub fn insert_cpu(&mut self, key: BitmapCacheKey, bitmap: CpuBitmap) -> bool {
        self.cpu.insert(key, bitmap)
    }

    /// Retrieves a decoded bitmap from Tier-1 CPU RAM cache.
    pub fn get_cpu(&mut self, key: &BitmapCacheKey) -> Option<&CpuBitmap> {
        self.cpu.get(key)
    }

    /// Handles GPU device loss by purging all Tier-2 VRAM textures while
    /// keeping Tier-1 CPU RAM bitmaps warm for instant re-upload.
    pub fn on_device_lost(&mut self, new_generation: GenerationId) -> usize {
        self.gpu.sync_generation(new_generation)
    }

    /// Resolves a GPU texture for `key` under `current_generation`:
    ///
    /// 1. Tier-2 GPU hit (same `GenerationId`) → returns immediately.
    /// 2. Tier-1 CPU hit → invokes `gpu_uploader` to re-upload to VRAM without calling `cpu_loader`.
    /// 3. Full miss → invokes `cpu_loader`, caches in Tier 1, uploads via `gpu_uploader`, caches in Tier 2.
    pub fn resolve<FCpu, FGpu>(
        &mut self,
        key: &BitmapCacheKey,
        current_generation: GenerationId,
        cpu_loader: FCpu,
        gpu_uploader: FGpu,
    ) -> GfxResult<T>
    where
        T: Clone,
        FCpu: FnOnce(&BitmapCacheKey) -> GfxResult<CpuBitmap>,
        FGpu: FnOnce(&CpuBitmap) -> GfxResult<T>,
    {
        if let Some(hit) = self.gpu.get(key, current_generation) {
            return Ok(hit.clone());
        }

        let cpu_bitmap = if let Some(cached) = self.cpu.get(key) {
            cached.clone()
        } else {
            let loaded = cpu_loader(key)?;
            self.cpu.insert(key.clone(), loaded.clone());
            loaded
        };

        let uploaded = gpu_uploader(&cpu_bitmap)?;
        let _ = self.gpu.insert(
            key.clone(),
            uploaded.clone(),
            current_generation,
            cpu_bitmap.byte_len(),
        );
        Ok(uploaded)
    }

    /// Returns Tier-1 CPU RAM cache statistics.
    #[must_use]
    pub fn cpu_stats(&self) -> CacheStats {
        self.cpu.stats()
    }

    /// Returns Tier-2 GPU VRAM cache statistics.
    #[must_use]
    pub fn gpu_stats(&self) -> CacheStats {
        self.gpu.stats()
    }
}
