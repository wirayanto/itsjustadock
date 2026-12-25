//! Two-tier bounded LRU bitmap and resource caching (`RESEARCH.md` Topic 38).

mod bitmap;
mod lru;

pub use bitmap::{
    BitmapCacheKey, CpuBitmap, CpuBitmapCache, DEFAULT_CPU_CACHE_MAX_BYTES,
    DEFAULT_CPU_CACHE_MAX_ENTRIES, DEFAULT_GPU_CACHE_MAX_BYTES, DEFAULT_GPU_CACHE_MAX_ENTRIES,
    GpuBitmapCache, GpuBitmapEntry, TwoTierBitmapCache, checked_bgra_byte_len,
};
pub use lru::{BoundedLruCache, CacheStats};
