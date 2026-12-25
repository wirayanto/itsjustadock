//! Size-keyed, `GenerationId`-tagged Direct2D `ID2D1PathGeometry1` cache for
//! pure-Rust G2 Continuous-Curvature Squircle paths (`RESEARCH.md` Risk R7).

#![cfg(windows)]

use ijad_core::RectDip;
use ijad_flavour::{PathCommand, build_squircle_path};
use windows_canvas::{GpuDevice, Path, PathBuilder, Vector2};

use crate::cache::{BoundedLruCache, CacheStats};
use crate::device::GenerationId;
use crate::error::{GfxError, GfxResult};

/// Default maximum cached Direct2D Squircle geometries across active surfaces.
pub const DEFAULT_SQUIRCLE_CACHE_ENTRIES: usize = 64;
/// Nominal estimated byte weight per cached Direct2D path geometry entry.
const ESTIMATED_PATH_BYTES: usize = 512;

/// Quantized millidip geometry key ensuring exact deterministic cache lookup.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
struct SquircleCacheKey {
    x_mdip: i32,
    y_mdip: i32,
    w_mdip: i32,
    h_mdip: i32,
    radius_mdip: i32,
    smoothing_milli: i32,
}

impl SquircleCacheKey {
    fn from_params(rect: RectDip, radius_dip: f32, smoothing: f32) -> Self {
        let q = |v: f32| -> i32 {
            if v.is_finite() {
                (v * 1000.0).round() as i32
            } else {
                0
            }
        };
        Self {
            x_mdip: q(rect.x),
            y_mdip: q(rect.y),
            w_mdip: q(rect.width),
            h_mdip: q(rect.height),
            radius_mdip: q(radius_dip),
            smoothing_milli: q(smoothing),
        }
    }
}

/// LRU cache of Direct2D [`windows_canvas::Path`] geometries tagged with [`GenerationId`].
pub struct SquircleGeometryCache {
    active_generation: GenerationId,
    inner: BoundedLruCache<SquircleCacheKey, Path>,
}

impl Default for SquircleGeometryCache {
    fn default() -> Self {
        Self::new(GenerationId::INITIAL, DEFAULT_SQUIRCLE_CACHE_ENTRIES)
    }
}

impl SquircleGeometryCache {
    /// Creates an empty geometry cache bound to `initial_generation`.
    #[must_use]
    pub fn new(initial_generation: GenerationId, max_entries: usize) -> Self {
        Self {
            active_generation: initial_generation,
            inner: BoundedLruCache::new(
                max_entries,
                max_entries.saturating_mul(ESTIMATED_PATH_BYTES),
            ),
        }
    }

    /// Purges all cached geometries if `generation` differs from the active generation.
    /// Returns the number of stale geometries purged.
    pub fn sync_generation(&mut self, generation: GenerationId) -> usize {
        if self.active_generation == generation {
            return 0;
        }
        self.active_generation = generation;
        self.inner.clear()
    }

    /// Clears all cached geometries and returns the number dropped.
    pub fn clear(&mut self) -> usize {
        self.inner.clear()
    }

    /// Returns cache statistics.
    #[must_use]
    pub fn stats(&self) -> CacheStats {
        self.inner.stats()
    }

    /// Returns a cached Direct2D G2 Squircle [`Path`] for `(rect, radius_dip, smoothing)`,
    /// building and caching it if absent or after a [`GenerationId`] bump.
    pub fn get_or_build(
        &mut self,
        device: &GpuDevice,
        generation: GenerationId,
        rect: RectDip,
        radius_dip: f32,
        smoothing: f32,
    ) -> GfxResult<Path> {
        let _ = self.sync_generation(generation);
        let key = SquircleCacheKey::from_params(rect, radius_dip, smoothing);
        if let Some(hit) = self.inner.get(&key) {
            return Ok(hit.clone());
        }

        let built = build_d2d_squircle_path(device, rect, radius_dip, smoothing)?;
        let _ = self.inner.insert(key, built.clone(), ESTIMATED_PATH_BYTES);
        Ok(built)
    }
}

/// Translates `ijad_flavour::build_squircle_path` directly into a closed
/// Direct2D `ID2D1PathGeometry1` via `windows_canvas::PathBuilder`.
pub fn build_d2d_squircle_path(
    device: &GpuDevice,
    rect: RectDip,
    radius_dip: f32,
    smoothing: f32,
) -> GfxResult<Path> {
    let squircle = build_squircle_path(rect, radius_dip, smoothing);
    if squircle.commands.is_empty() {
        return Err(GfxError::InvalidParameter {
            name: "rect",
            reason: "squircle bounds must have positive width and height".to_owned(),
        });
    }

    enum BuilderState {
        Idle(PathBuilder),
        Open(windows_canvas::PathFigure),
    }

    let initial = PathBuilder::new(device).map_err(|err| GfxError::Direct2D {
        api: "PathBuilder::new",
        detail: err.to_string(),
    })?;
    let mut state = BuilderState::Idle(initial);

    for cmd in squircle.commands {
        state = match (state, cmd) {
            (BuilderState::Idle(builder), PathCommand::MoveTo(pt)) => {
                BuilderState::Open(builder.begin(Vector2::new(pt.x, pt.y)))
            }
            (BuilderState::Open(fig), PathCommand::MoveTo(pt)) => {
                BuilderState::Open(fig.close().begin(Vector2::new(pt.x, pt.y)))
            }
            (BuilderState::Open(fig), PathCommand::LineTo(pt)) => {
                BuilderState::Open(fig.line_to(Vector2::new(pt.x, pt.y)))
            }
            (BuilderState::Open(fig), PathCommand::CubicTo { ctrl1, ctrl2, to }) => {
                BuilderState::Open(fig.bezier_to(
                    Vector2::new(ctrl1.x, ctrl1.y),
                    Vector2::new(ctrl2.x, ctrl2.y),
                    Vector2::new(to.x, to.y),
                ))
            }
            (BuilderState::Open(fig), PathCommand::Close) => BuilderState::Idle(fig.close()),
            (idle @ BuilderState::Idle(_), _) => idle,
        };
    }

    let builder = match state {
        BuilderState::Idle(b) => b,
        BuilderState::Open(fig) => fig.close(),
    };

    builder.build().map_err(|err| GfxError::Direct2D {
        api: "PathBuilder::build",
        detail: err.to_string(),
    })
}
