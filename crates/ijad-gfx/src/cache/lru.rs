//! Deterministic, zero-`unsafe` bounded LRU cache enforcing both maximum entry
//! count and maximum memory byte budgets (`RESEARCH.md` Topic 38).

use std::collections::{BTreeMap, HashMap};
use std::hash::Hash;

/// Runtime hit/miss/eviction statistics for a [`BoundedLruCache`].
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct CacheStats {
    /// Current number of live cached entries.
    pub entries: usize,
    /// Current sum of tracked byte sizes across all live entries.
    pub total_bytes: usize,
    /// Maximum allowed live entry count.
    pub max_entries: usize,
    /// Maximum allowed tracked byte size.
    pub max_bytes: usize,
    /// Cumulative cache hits.
    pub hits: u64,
    /// Cumulative cache misses.
    pub misses: u64,
    /// Cumulative entries evicted due to entry or byte limits.
    pub evictions: u64,
}

#[derive(Debug)]
struct LruEntry<V> {
    value: V,
    bytes: usize,
    tick: u64,
}

/// Deterministic LRU cache bounded by both entry count and byte size.
///
/// Uses a `HashMap` + monotonic tick `BTreeMap` so lookup, touch, and eviction
/// remain `O(log N)` with zero `unsafe` pointers or index-invalidation hazards.
#[derive(Debug)]
pub struct BoundedLruCache<K, V> {
    entries: HashMap<K, LruEntry<V>>,
    recency: BTreeMap<u64, K>,
    next_tick: u64,
    total_bytes: usize,
    max_entries: usize,
    max_bytes: usize,
    hits: u64,
    misses: u64,
    evictions: u64,
}

impl<K, V> BoundedLruCache<K, V>
where
    K: Eq + Hash + Clone,
{
    /// Creates an empty cache bounded by `max_entries` and `max_bytes`.
    #[must_use]
    pub fn new(max_entries: usize, max_bytes: usize) -> Self {
        Self {
            entries: HashMap::new(),
            recency: BTreeMap::new(),
            next_tick: 1,
            total_bytes: 0,
            max_entries,
            max_bytes,
            hits: 0,
            misses: 0,
            evictions: 0,
        }
    }

    /// Returns the number of currently stored entries.
    #[must_use]
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    /// Returns `true` if no entries are cached.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// Returns total tracked bytes currently held in the cache.
    #[must_use]
    pub const fn total_bytes(&self) -> usize {
        self.total_bytes
    }

    /// Returns a snapshot of current cache metrics and budgets.
    #[must_use]
    pub fn stats(&self) -> CacheStats {
        CacheStats {
            entries: self.entries.len(),
            total_bytes: self.total_bytes,
            max_entries: self.max_entries,
            max_bytes: self.max_bytes,
            hits: self.hits,
            misses: self.misses,
            evictions: self.evictions,
        }
    }

    /// Returns `true` if `key` is currently cached without changing its recency.
    #[must_use]
    pub fn contains_key(&self, key: &K) -> bool {
        self.entries.contains_key(key)
    }

    /// Peeks at a cached value without updating LRU recency or hit/miss stats.
    #[must_use]
    pub fn peek(&self, key: &K) -> Option<&V> {
        self.entries.get(key).map(|entry| &entry.value)
    }

    /// Retrieves a cached value and promotes it to most-recently-used.
    pub fn get(&mut self, key: &K) -> Option<&V> {
        if !self.entries.contains_key(key) {
            self.misses = self.misses.saturating_add(1);
            return None;
        }
        let new_tick = self.alloc_tick();
        self.hits = self.hits.saturating_add(1);
        let entry = self.entries.get_mut(key)?;
        let old_tick = entry.tick;
        entry.tick = new_tick;
        self.recency.remove(&old_tick);
        self.recency.insert(new_tick, key.clone());
        Some(&entry.value)
    }

    /// Inserts or replaces `key` with `value` consuming `bytes`, evicting
    /// least-recently-used entries as needed to stay within configured budgets.
    ///
    /// Returns `true` if the entry was retained in cache, or `false` if the
    /// entry alone exceeds `max_bytes` or `max_entries == 0` (in which case
    /// any previous entry for `key` is removed and the oversized entry is not stored).
    pub fn insert(&mut self, key: K, value: V, bytes: usize) -> bool {
        let _ = self.remove(&key);

        if self.max_entries == 0 || bytes > self.max_bytes {
            return false;
        }

        while self.entries.len() >= self.max_entries
            || self.total_bytes.saturating_add(bytes) > self.max_bytes
        {
            if !self.evict_oldest() {
                break;
            }
        }

        let tick = self.alloc_tick();
        self.entries
            .insert(key.clone(), LruEntry { value, bytes, tick });
        self.recency.insert(tick, key);
        self.total_bytes = self.total_bytes.saturating_add(bytes);
        true
    }

    /// Removes `key` from the cache if present and returns its stored value.
    pub fn remove(&mut self, key: &K) -> Option<V> {
        let removed = self.entries.remove(key)?;
        self.recency.remove(&removed.tick);
        self.total_bytes = self.total_bytes.saturating_sub(removed.bytes);
        Some(removed.value)
    }

    /// Drops all entries from the cache and returns the number of purged items.
    pub fn clear(&mut self) -> usize {
        let count = self.entries.len();
        self.entries.clear();
        self.recency.clear();
        self.total_bytes = 0;
        count
    }

    /// Evicts the least-recently-used entry, returning `true` if one existed.
    fn evict_oldest(&mut self) -> bool {
        let Some((_tick, oldest_key)) = self.recency.pop_first() else {
            return false;
        };
        if let Some(removed) = self.entries.remove(&oldest_key) {
            self.total_bytes = self.total_bytes.saturating_sub(removed.bytes);
            self.evictions = self.evictions.saturating_add(1);
            return true;
        }
        false
    }

    fn alloc_tick(&mut self) -> u64 {
        let tick = self.next_tick;
        self.next_tick = self.next_tick.saturating_add(1);
        tick
    }
}
