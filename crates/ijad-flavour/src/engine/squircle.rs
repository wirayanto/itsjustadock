//! Pure-Rust G2 Continuous-Curvature Squircle cubic Bezier solver
//! (`TECHNICAL_DESIGN.md` Section 4.2, `RESEARCH.md` Topic 113).
//!
//! Converts `(rect, radius, smoothing: 0.0..=1.0)` into a closed, 4-way
//! symmetric vector path ready for Direct2D (`ID2D1PathGeometry`) and Windows
//! Composition (`CompositionPathGeometry` / `CreateGeometricClip`):
//!
//! - When `smoothing == 0.0`: emits standard circular quarter-arc cubic Beziers
//!   and flags [`SquirclePath::uses_rounded_rect_fast_path`] so `ijad-gfx` can
//!   take the zero-tessellation `CompositionRoundedRectangleGeometry` fast path.
//! - When `smoothing > 0.0` (e.g., `Glass` at `0.6`): constructs exact **G2
//!   continuous** corners where each corner's entry/exit cubic Bezier satisfies:
//!   - Position and tangent continuity (`G1`) at both the straight edge and
//!     central circular arc;
//!   - Exact zero curvature `κ(0) = 0` at the straight-edge join;
//!   - Exact circular arc curvature `κ(1) = 1 / r` at the central arc join.

use std::f64::consts::FRAC_PI_2;

use ijad_core::{PointDip, RectDip};
use serde::{Deserialize, Serialize};

/// Quarter-circle cubic Bezier handle ratio `4 * (sqrt(2) - 1) / 3`.
const QUARTER_CIRCLE_KAPPA: f64 = 0.552_284_749_830_793_6;

/// Geometric epsilon below which a radius or straight edge segment collapses.
const GEOM_EPSILON: f64 = 1.0e-5;

/// Single drawing command in a closed vector path (directly translatable to
/// Direct2D `ID2D1GeometrySink` calls).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub enum PathCommand {
    /// Begins the closed figure at the given DIP point (`BeginFigure`).
    MoveTo(PointDip),
    /// Straight line segment to `PointDip` (`AddLine`).
    LineTo(PointDip),
    /// Cubic Bezier segment (`AddBezier`).
    CubicTo {
        /// First control point.
        ctrl1: PointDip,
        /// Second control point.
        ctrl2: PointDip,
        /// Segment endpoint.
        to: PointDip,
    },
    /// Closes the active figure (`EndFigure(D2D1_FIGURE_END_CLOSED)`).
    Close,
}

/// Closed vector path produced by [`build_squircle_path`].
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SquirclePath {
    /// Original sanitized bounding rectangle.
    pub bounds: RectDip,
    /// Clamped corner radius actually applied (`<= min(w, h) / 2`).
    pub effective_radius: f32,
    /// Clamped smoothing factor actually applied (`0.0..=1.0`, reduced automatically
    /// if the rectangle is too narrow to hold the full `r * (1 + s)` inset).
    pub effective_smoothing: f32,
    /// Ordered Direct2D-ready path commands.
    pub commands: Vec<PathCommand>,
}

impl SquirclePath {
    /// Returns `true` if `ijad-gfx` can bypass custom `ID2D1PathGeometry` clipping
    /// and use `CompositionRoundedRectangleGeometry` instead.
    #[must_use]
    pub fn uses_rounded_rect_fast_path(&self) -> bool {
        self.effective_smoothing <= GEOM_EPSILON as f32
    }

    /// Returns `true` if the path starts with [`PathCommand::MoveTo`] and ends
    /// with [`PathCommand::Close`].
    #[must_use]
    pub fn is_closed(&self) -> bool {
        matches!(self.commands.first(), Some(PathCommand::MoveTo(_)))
            && matches!(self.commands.last(), Some(PathCommand::Close))
    }

    /// Returns the starting point of the closed figure, if non-empty.
    #[must_use]
    pub fn start_point(&self) -> Option<PointDip> {
        match self.commands.first() {
            Some(PathCommand::MoveTo(pt)) => Some(*pt),
            _ => None,
        }
    }

    /// Returns the final endpoint immediately preceding [`PathCommand::Close`].
    #[must_use]
    pub fn end_point(&self) -> Option<PointDip> {
        self.commands.iter().rev().find_map(|cmd| match cmd {
            PathCommand::MoveTo(pt) | PathCommand::LineTo(pt) => Some(*pt),
            PathCommand::CubicTo { to, .. } => Some(*to),
            PathCommand::Close => None,
        })
    }

    /// Returns `true` if every coordinate in every command is finite (zero `NaN`/`Inf`).
    #[must_use]
    pub fn all_points_finite(&self) -> bool {
        self.commands.iter().all(|cmd| match cmd {
            PathCommand::MoveTo(p) | PathCommand::LineTo(p) => p.x.is_finite() && p.y.is_finite(),
            PathCommand::CubicTo { ctrl1, ctrl2, to } => {
                ctrl1.x.is_finite()
                    && ctrl1.y.is_finite()
                    && ctrl2.x.is_finite()
                    && ctrl2.y.is_finite()
                    && to.x.is_finite()
                    && to.y.is_finite()
            }
            PathCommand::Close => true,
        })
    }

    /// Samples points along all path segments for geometric validation, hit-testing,
    /// or polygon fallback.
    #[must_use]
    pub fn sample_points(&self, steps_per_curve: usize) -> Vec<PointDip> {
        let steps = steps_per_curve.max(1);
        let mut points = Vec::new();
        let mut current = PointDip::new(0.0, 0.0);

        for cmd in &self.commands {
            match *cmd {
                PathCommand::MoveTo(p) => {
                    current = p;
                    points.push(p);
                }
                PathCommand::LineTo(p) => {
                    current = p;
                    points.push(p);
                }
                PathCommand::CubicTo { ctrl1, ctrl2, to } => {
                    for i in 1..=steps {
                        let t = i as f64 / steps as f64;
                        points.push(eval_cubic(current, ctrl1, ctrl2, to, t));
                    }
                    current = to;
                }
                PathCommand::Close => {}
            }
        }
        points
    }

    /// Computes the tight axis-aligned bounding box of sampled path points.
    #[must_use]
    pub fn sampled_bounding_box(&self, steps_per_curve: usize) -> Option<RectDip> {
        let pts = self.sample_points(steps_per_curve);
        let first = *pts.first()?;
        let mut min_x = first.x;
        let mut max_x = first.x;
        let mut min_y = first.y;
        let mut max_y = first.y;
        for pt in pts.into_iter().skip(1) {
            min_x = min_x.min(pt.x);
            max_x = max_x.max(pt.x);
            min_y = min_y.min(pt.y);
            max_y = max_y.max(pt.y);
        }
        Some(RectDip::from_edges(min_x, min_y, max_x, max_y))
    }
}

/// Computes the concentric outer corner radius (`radius_outer = radius_inner + padding`)
/// recommended for nested containers (`RESEARCH.md` Topic 102).
#[must_use]
pub fn concentric_outer_radius(inner_radius: f32, padding: f32) -> f32 {
    let r = if inner_radius.is_finite() {
        inner_radius.max(0.0)
    } else {
        0.0
    };
    let p = if padding.is_finite() {
        padding.max(0.0)
    } else {
        0.0
    };
    r + p
}

/// Computes the concentric inner corner radius (`max(0, radius_outer - padding)`).
#[must_use]
pub fn concentric_inner_radius(outer_radius: f32, padding: f32) -> f32 {
    let r = if outer_radius.is_finite() {
        outer_radius.max(0.0)
    } else {
        0.0
    };
    let p = if padding.is_finite() {
        padding.max(0.0)
    } else {
        0.0
    };
    (r - p).max(0.0)
}

/// Builds a closed, 4-way symmetric G2 Continuous-Curvature Squircle (or circular
/// rounded rectangle when `smoothing == 0.0`) inscribed in `rect`.
#[must_use]
pub fn build_squircle_path(rect: RectDip, radius: f32, smoothing: f32) -> SquirclePath {
    let bounds = RectDip::new(rect.x, rect.y, rect.width, rect.height);
    if bounds.width <= 0.0 || bounds.height <= 0.0 {
        return SquirclePath {
            bounds,
            effective_radius: 0.0,
            effective_smoothing: 0.0,
            commands: Vec::new(),
        };
    }

    let w = f64::from(bounds.width);
    let h = f64::from(bounds.height);
    let half_min = 0.5 * w.min(h);

    let r = if radius.is_finite() {
        f64::from(radius).clamp(0.0, half_min)
    } else {
        0.0
    };
    let requested_s = if smoothing.is_finite() {
        f64::from(smoothing).clamp(0.0, 1.0)
    } else {
        0.0
    };

    // Sharp rectangle fast path.
    if r <= GEOM_EPSILON {
        let x0 = bounds.x;
        let y0 = bounds.y;
        let x1 = bounds.x + bounds.width;
        let y1 = bounds.y + bounds.height;
        return SquirclePath {
            bounds,
            effective_radius: 0.0,
            effective_smoothing: 0.0,
            commands: vec![
                PathCommand::MoveTo(PointDip::new(x0, y0)),
                PathCommand::LineTo(PointDip::new(x1, y0)),
                PathCommand::LineTo(PointDip::new(x1, y1)),
                PathCommand::LineTo(PointDip::new(x0, y1)),
                PathCommand::LineTo(PointDip::new(x0, y0)),
                PathCommand::Close,
            ],
        };
    }

    // Clamp corner inset `p = r * (1 + s)` so corners never cross the midpoint of
    // the shorter edge, guaranteeing strict convexity and 4-way symmetry.
    let p = (r * (1.0 + requested_s)).min(half_min);
    let effective_s = ((p / r) - 1.0).clamp(0.0, requested_s);

    let x0 = f64::from(bounds.x);
    let y0 = f64::from(bounds.y);
    let x1 = x0 + w;
    let y1 = y0 + h;

    let mut commands = Vec::with_capacity(20);
    let start = PointDip::new((x0 + p) as f32, y0 as f32);
    commands.push(PathCommand::MoveTo(start));

    // Top straight edge.
    if w - 2.0 * p > GEOM_EPSILON {
        commands.push(PathCommand::LineTo(PointDip::new(
            (x1 - p) as f32,
            y0 as f32,
        )));
    }

    let corner = CanonicalCorner::compute(r, p, effective_s);

    // 1. Top-Right corner: enters from top (-x), exits down right (+y).
    corner.emit(x1, y0, (-1.0, 0.0), (0.0, 1.0), &mut commands);

    // Right straight edge.
    if h - 2.0 * p > GEOM_EPSILON {
        commands.push(PathCommand::LineTo(PointDip::new(
            x1 as f32,
            (y1 - p) as f32,
        )));
    }

    // 2. Bottom-Right corner: enters from right (-y), exits along bottom (-x).
    corner.emit(x1, y1, (0.0, -1.0), (-1.0, 0.0), &mut commands);

    // Bottom straight edge.
    if w - 2.0 * p > GEOM_EPSILON {
        commands.push(PathCommand::LineTo(PointDip::new(
            (x0 + p) as f32,
            y1 as f32,
        )));
    }

    // 3. Bottom-Left corner: enters from bottom (+x), exits up left (-y).
    corner.emit(x0, y1, (1.0, 0.0), (0.0, -1.0), &mut commands);

    // Left straight edge.
    if h - 2.0 * p > GEOM_EPSILON {
        commands.push(PathCommand::LineTo(PointDip::new(
            x0 as f32,
            (y0 + p) as f32,
        )));
    }

    // 4. Top-Left corner: enters from left (+y), exits along top (+x) back to `start`.
    corner.emit(x0, y0, (0.0, 1.0), (1.0, 0.0), &mut commands);

    commands.push(PathCommand::Close);

    SquirclePath {
        bounds,
        effective_radius: r as f32,
        effective_smoothing: effective_s as f32,
        commands,
    }
}

/// Evaluates the signed curvature magnitude `κ(t) = |B'(t) × B''(t)| / ||B'(t)||^3`
/// of a cubic Bezier segment at parameter `t ∈ [0.0, 1.0]`.
///
/// Exposed for deterministic G2 curvature-continuity verification tests.
#[must_use]
pub fn cubic_bezier_curvature(
    p0: PointDip,
    p1: PointDip,
    p2: PointDip,
    p3: PointDip,
    t: f64,
) -> f64 {
    let t = t.clamp(0.0, 1.0);
    let u = 1.0 - t;

    let d1x = 3.0 * u * u * (f64::from(p1.x) - f64::from(p0.x))
        + 6.0 * u * t * (f64::from(p2.x) - f64::from(p1.x))
        + 3.0 * t * t * (f64::from(p3.x) - f64::from(p2.x));
    let d1y = 3.0 * u * u * (f64::from(p1.y) - f64::from(p0.y))
        + 6.0 * u * t * (f64::from(p2.y) - f64::from(p1.y))
        + 3.0 * t * t * (f64::from(p3.y) - f64::from(p2.y));

    let d2x = 6.0 * u * (f64::from(p2.x) - 2.0 * f64::from(p1.x) + f64::from(p0.x))
        + 6.0 * t * (f64::from(p3.x) - 2.0 * f64::from(p2.x) + f64::from(p1.x));
    let d2y = 6.0 * u * (f64::from(p2.y) - 2.0 * f64::from(p1.y) + f64::from(p0.y))
        + 6.0 * t * (f64::from(p3.y) - 2.0 * f64::from(p2.y) + f64::from(p1.y));

    let speed_sq = d1x * d1x + d1y * d1y;
    if speed_sq <= 1.0e-18 {
        return 0.0;
    }
    let cross = (d1x * d2y - d1y * d2x).abs();
    cross / (speed_sq * speed_sq.sqrt())
}

/// Canonical corner geometry in local `(u, v)` coordinates where the corner vertex
/// is `(0, 0)`, entry occurs at `(p, 0)`, and exit occurs at `(0, p)`.
#[derive(Debug, Clone, Copy)]
enum CanonicalCorner {
    /// Standard circular quarter-arc (`smoothing == 0.0`): 1 cubic Bezier.
    Circular { r: f64, handle: f64 },
    /// Exact G2 continuous-curvature corner (`smoothing > 0.0`):
    /// entry transition cubic + optional central circular arc cubic + mirrored exit cubic.
    G2Squircle {
        p: f64,
        x1: f64,
        x2: f64,
        arc_start: (f64, f64),
        arc_end: (f64, f64),
        arc_ctrl: Option<((f64, f64), (f64, f64))>,
    },
}

impl CanonicalCorner {
    fn compute(r: f64, p: f64, smoothing: f64) -> Self {
        if smoothing <= GEOM_EPSILON {
            return Self::Circular {
                r,
                handle: r * (1.0 - QUARTER_CIRCLE_KAPPA),
            };
        }

        // Transition sweep angle alpha in (0, pi/4]; central arc sweep theta = pi/2 - 2*alpha.
        let alpha = (FRAC_PI_2 * 0.5) * smoothing;
        let half_alpha = 0.5 * alpha;
        let sin_a = alpha.sin();
        let cos_a = alpha.cos();
        let sin_ha = half_alpha.sin();
        let cos_ha = half_alpha.cos();
        let tan_ha = sin_ha / cos_ha;

        // Point where entry transition meets the inscribed circular arc of radius `r`:
        let ax0 = r * (1.0 - sin_a);
        let ay0 = r * (1.0 - cos_a);

        // Exact G1 + G2 control points lying on the entry edge (v = 0):
        //   P0 = (p, 0), P1 = (x1, 0), P2 = (x2, 0), P3 = (ax0, ay0)
        // Guarantees:
        //   - kappa(0) = 0 (P0, P1, P2 collinear on v = 0)
        //   - tangent at P3 matches circle tangent (-cos_a, sin_a)
        //   - kappa(1) = (2 * b * sin_a) / (3 * L^2) = 1 / r
        let x2 = r * (1.0 - tan_ha);
        let b = (3.0 * r * sin_ha) / (4.0 * cos_ha * cos_ha * cos_ha);
        let x1 = (x2 + b).min(p);

        let theta = FRAC_PI_2 - 2.0 * alpha;
        let arc_ctrl = if theta > GEOM_EPSILON {
            let k = (4.0 / 3.0) * r * (theta / 4.0).tan();
            let c1 = (ax0 - k * cos_a, ay0 + k * sin_a);
            let c2 = (c1.1, c1.0);
            Some((c1, c2))
        } else {
            None
        };

        Self::G2Squircle {
            p,
            x1,
            x2,
            arc_start: (ax0, ay0),
            arc_end: (ay0, ax0),
            arc_ctrl,
        }
    }

    fn emit(self, ox: f64, oy: f64, u: (f64, f64), v: (f64, f64), out: &mut Vec<PathCommand>) {
        let map = |(uc, vc): (f64, f64)| -> PointDip {
            PointDip::new(
                (ox + uc * u.0 + vc * v.0) as f32,
                (oy + uc * u.1 + vc * v.1) as f32,
            )
        };

        match self {
            Self::Circular { r, handle } => {
                out.push(PathCommand::CubicTo {
                    ctrl1: map((handle, 0.0)),
                    ctrl2: map((0.0, handle)),
                    to: map((0.0, r)),
                });
            }
            Self::G2Squircle {
                p,
                x1,
                x2,
                arc_start,
                arc_end,
                arc_ctrl,
            } => {
                // Segment 1: straight-edge-to-arc G2 transition.
                out.push(PathCommand::CubicTo {
                    ctrl1: map((x1, 0.0)),
                    ctrl2: map((x2, 0.0)),
                    to: map(arc_start),
                });

                // Segment 2: central circular arc (omitted cleanly at smoothing == 1.0).
                if let Some((c1, c2)) = arc_ctrl {
                    out.push(PathCommand::CubicTo {
                        ctrl1: map(c1),
                        ctrl2: map(c2),
                        to: map(arc_end),
                    });
                }

                // Segment 3: exact 45°-mirrored arc-to-straight-edge G2 transition.
                out.push(PathCommand::CubicTo {
                    ctrl1: map((0.0, x2)),
                    ctrl2: map((0.0, x1)),
                    to: map((0.0, p)),
                });
            }
        }
    }
}

fn eval_cubic(p0: PointDip, p1: PointDip, p2: PointDip, p3: PointDip, t: f64) -> PointDip {
    let u = 1.0 - t;
    let b0 = u * u * u;
    let b1 = 3.0 * u * u * t;
    let b2 = 3.0 * u * t * t;
    let b3 = t * t * t;

    let x =
        b0 * f64::from(p0.x) + b1 * f64::from(p1.x) + b2 * f64::from(p2.x) + b3 * f64::from(p3.x);
    let y =
        b0 * f64::from(p0.y) + b1 * f64::from(p1.y) + b2 * f64::from(p2.y) + b3 * f64::from(p3.y);

    PointDip::new(x as f32, y as f32)
}
