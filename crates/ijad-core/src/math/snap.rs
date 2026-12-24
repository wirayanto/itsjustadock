//! Magnetic snap alignment solver for Desktop Zones and Widgets (`RESEARCH.md` Topic 57).
//!
//! Snaps dragged rectangle edges and centers to monitor work-area margins,
//! peer Zone/Widget boundaries (both flush alignment and adjacent gap spacing),
//! and an optional layout grid within a configurable threshold (default `8 DIP`),
//! emitting exact accent guide segments for Direct2D rendering.

use serde::{Deserialize, Serialize};

use crate::domain::geometry::RectDip;

/// Default magnetic snap pull distance in DIPs (`RESEARCH.md` Topic 57).
pub const DEFAULT_SNAP_THRESHOLD_DIP: f32 = 8.0;

/// Configuration parameters for [`solve_magnetic_snap`].
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct SnapConfig {
    /// Maximum distance in DIPs at which magnetic attraction engages (default `8.0`).
    pub threshold_dip: f32,
    /// Margin inset inside the monitor work area (default `8.0` DIP).
    pub work_area_margin_dip: f32,
    /// Preferred spacing gap when snapping adjacent to a peer Zone/Widget (default `8.0` DIP).
    pub peer_gap_dip: f32,
    /// Optional layout grid pitch in DIPs (e.g., `Some(8.0)` or `None`).
    pub grid_size_dip: Option<f32>,
    /// Enable snapping to monitor work-area borders and centerlines.
    pub snap_to_work_area: bool,
    /// Enable snapping to peer Zone/Widget edges and centerlines.
    pub snap_to_peers: bool,
}

impl Default for SnapConfig {
    fn default() -> Self {
        Self {
            threshold_dip: DEFAULT_SNAP_THRESHOLD_DIP,
            work_area_margin_dip: 8.0,
            peer_gap_dip: 8.0,
            grid_size_dip: None,
            snap_to_work_area: true,
            snap_to_peers: true,
        }
    }
}

/// Axis orientation of a visual alignment guide line.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SnapGuideOrientation {
    /// Vertical line at constant `x = position_dip` spanning `y ∈ [span_start_dip, span_end_dip]`.
    Vertical,
    /// Horizontal line at constant `y = position_dip` spanning `x ∈ [span_start_dip, span_end_dip]`.
    Horizontal,
}

/// Semantic origin of a snap alignment guide.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SnapGuideKind {
    /// Aligned with monitor work-area margin boundary.
    MonitorEdge,
    /// Aligned with monitor work-area centerline.
    MonitorCenter,
    /// Aligned flush or spaced against a peer Zone/Widget edge.
    PeerEdge,
    /// Aligned with a peer Zone/Widget centerline.
    PeerCenter,
    /// Aligned to the layout grid.
    Grid,
}

/// Visual accent guide segment emitted when magnetic snap engages.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct SnapGuide {
    /// Vertical or horizontal guide line.
    pub orientation: SnapGuideOrientation,
    /// Constant coordinate (`x` for vertical, `y` for horizontal) in DIPs.
    pub position_dip: f32,
    /// Start coordinate along the perpendicular axis in DIPs.
    pub span_start_dip: f32,
    /// End coordinate along the perpendicular axis in DIPs.
    pub span_end_dip: f32,
    /// Source category of the guide line.
    pub kind: SnapGuideKind,
}

/// Output of [`solve_magnetic_snap`].
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SnapResult {
    /// Snapped rectangle (width and height always match the input candidate).
    pub rect: RectDip,
    /// `true` if horizontal snapping engaged.
    pub snapped_x: bool,
    /// `true` if vertical snapping engaged.
    pub snapped_y: bool,
    /// Active accent guide lines to render during drag feedback.
    pub guides: Vec<SnapGuide>,
}

#[derive(Debug, Clone, Copy)]
struct AxisCandidate {
    delta: f32,
    abs_delta: f32,
    guide_pos: f32,
    span_start: f32,
    span_end: f32,
    kind: SnapGuideKind,
}

/// Solves independent horizontal and vertical magnetic snapping for `candidate`
/// against `work_area`, `peers`, and an optional layout grid.
#[must_use]
pub fn solve_magnetic_snap(
    candidate: RectDip,
    work_area: RectDip,
    peers: &[RectDip],
    config: &SnapConfig,
) -> SnapResult {
    let threshold = if config.threshold_dip.is_finite() {
        config.threshold_dip.max(0.0)
    } else {
        0.0
    };
    if threshold <= 0.0 {
        return SnapResult {
            rect: candidate,
            snapped_x: false,
            snapped_y: false,
            guides: Vec::new(),
        };
    }

    let margin = if config.work_area_margin_dip.is_finite() {
        config.work_area_margin_dip.max(0.0)
    } else {
        0.0
    };
    let peer_gap = if config.peer_gap_dip.is_finite() {
        config.peer_gap_dip.max(0.0)
    } else {
        0.0
    };

    let best_x = solve_axis_x(
        candidate, work_area, peers, config, threshold, margin, peer_gap,
    );
    let best_y = solve_axis_y(
        candidate, work_area, peers, config, threshold, margin, peer_gap,
    );

    let dx = best_x.map_or(0.0, |c| c.delta);
    let dy = best_y.map_or(0.0, |c| c.delta);
    let snapped_rect = RectDip::new(
        candidate.x + dx,
        candidate.y + dy,
        candidate.width,
        candidate.height,
    );

    let mut guides = Vec::with_capacity(2);
    if let Some(cx) = best_x {
        let span_start = cx.span_start.min(snapped_rect.top());
        let span_end = cx.span_end.max(snapped_rect.bottom());
        guides.push(SnapGuide {
            orientation: SnapGuideOrientation::Vertical,
            position_dip: cx.guide_pos,
            span_start_dip: span_start,
            span_end_dip: span_end,
            kind: cx.kind,
        });
    }
    if let Some(cy) = best_y {
        let span_start = cy.span_start.min(snapped_rect.left());
        let span_end = cy.span_end.max(snapped_rect.right());
        guides.push(SnapGuide {
            orientation: SnapGuideOrientation::Horizontal,
            position_dip: cy.guide_pos,
            span_start_dip: span_start,
            span_end_dip: span_end,
            kind: cy.kind,
        });
    }

    SnapResult {
        rect: snapped_rect,
        snapped_x: best_x.is_some(),
        snapped_y: best_y.is_some(),
        guides,
    }
}

fn consider(
    best: &mut Option<AxisCandidate>,
    delta: f32,
    threshold: f32,
    guide_pos: f32,
    span_start: f32,
    span_end: f32,
    kind: SnapGuideKind,
) {
    if !delta.is_finite() {
        return;
    }
    let abs_delta = delta.abs();
    if abs_delta > threshold {
        return;
    }
    let replace = match best {
        None => true,
        Some(current) => abs_delta + 1.0e-4 < current.abs_delta,
    };
    if replace {
        *best = Some(AxisCandidate {
            delta,
            abs_delta,
            guide_pos,
            span_start,
            span_end,
            kind,
        });
    }
}

fn solve_axis_x(
    candidate: RectDip,
    work_area: RectDip,
    peers: &[RectDip],
    config: &SnapConfig,
    threshold: f32,
    margin: f32,
    peer_gap: f32,
) -> Option<AxisCandidate> {
    let mut best: Option<AxisCandidate> = None;

    if config.snap_to_work_area && !work_area.is_empty() {
        let inner_left = work_area.left() + margin;
        let inner_right = work_area.right() - margin;
        let center_x = work_area.center_x();

        // Candidate left -> work area inner left
        consider(
            &mut best,
            inner_left - candidate.left(),
            threshold,
            inner_left,
            work_area.top(),
            work_area.bottom(),
            SnapGuideKind::MonitorEdge,
        );
        // Candidate right -> work area inner right
        consider(
            &mut best,
            inner_right - candidate.right(),
            threshold,
            inner_right,
            work_area.top(),
            work_area.bottom(),
            SnapGuideKind::MonitorEdge,
        );
        // Candidate center -> work area center
        consider(
            &mut best,
            center_x - candidate.center_x(),
            threshold,
            center_x,
            work_area.top(),
            work_area.bottom(),
            SnapGuideKind::MonitorCenter,
        );
    }

    if config.snap_to_peers {
        for peer in peers {
            // Flush edge alignment: left-to-left, right-to-right
            consider(
                &mut best,
                peer.left() - candidate.left(),
                threshold,
                peer.left(),
                peer.top(),
                peer.bottom(),
                SnapGuideKind::PeerEdge,
            );
            consider(
                &mut best,
                peer.right() - candidate.right(),
                threshold,
                peer.right(),
                peer.top(),
                peer.bottom(),
                SnapGuideKind::PeerEdge,
            );
            // Adjacent placement with peer_gap: candidate left after peer right
            let after_peer = peer.right() + peer_gap;
            consider(
                &mut best,
                after_peer - candidate.left(),
                threshold,
                after_peer,
                peer.top(),
                peer.bottom(),
                SnapGuideKind::PeerEdge,
            );
            // Adjacent placement with peer_gap: candidate right before peer left
            let before_peer = peer.left() - peer_gap;
            consider(
                &mut best,
                before_peer - candidate.right(),
                threshold,
                before_peer,
                peer.top(),
                peer.bottom(),
                SnapGuideKind::PeerEdge,
            );
            // Center alignment
            consider(
                &mut best,
                peer.center_x() - candidate.center_x(),
                threshold,
                peer.center_x(),
                peer.top(),
                peer.bottom(),
                SnapGuideKind::PeerCenter,
            );
        }
    }

    if let Some(grid) = config.grid_size_dip
        && grid.is_finite()
        && grid > 0.0
    {
        let origin_x = work_area.left();
        let rel = candidate.left() - origin_x;
        let snapped_x = origin_x + (rel / grid).round() * grid;
        consider(
            &mut best,
            snapped_x - candidate.left(),
            threshold,
            snapped_x,
            candidate.top(),
            candidate.bottom(),
            SnapGuideKind::Grid,
        );
    }

    best
}

fn solve_axis_y(
    candidate: RectDip,
    work_area: RectDip,
    peers: &[RectDip],
    config: &SnapConfig,
    threshold: f32,
    margin: f32,
    peer_gap: f32,
) -> Option<AxisCandidate> {
    let mut best: Option<AxisCandidate> = None;

    if config.snap_to_work_area && !work_area.is_empty() {
        let inner_top = work_area.top() + margin;
        let inner_bottom = work_area.bottom() - margin;
        let center_y = work_area.center_y();

        consider(
            &mut best,
            inner_top - candidate.top(),
            threshold,
            inner_top,
            work_area.left(),
            work_area.right(),
            SnapGuideKind::MonitorEdge,
        );
        consider(
            &mut best,
            inner_bottom - candidate.bottom(),
            threshold,
            inner_bottom,
            work_area.left(),
            work_area.right(),
            SnapGuideKind::MonitorEdge,
        );
        consider(
            &mut best,
            center_y - candidate.center_y(),
            threshold,
            center_y,
            work_area.left(),
            work_area.right(),
            SnapGuideKind::MonitorCenter,
        );
    }

    if config.snap_to_peers {
        for peer in peers {
            consider(
                &mut best,
                peer.top() - candidate.top(),
                threshold,
                peer.top(),
                peer.left(),
                peer.right(),
                SnapGuideKind::PeerEdge,
            );
            consider(
                &mut best,
                peer.bottom() - candidate.bottom(),
                threshold,
                peer.bottom(),
                peer.left(),
                peer.right(),
                SnapGuideKind::PeerEdge,
            );
            let below_peer = peer.bottom() + peer_gap;
            consider(
                &mut best,
                below_peer - candidate.top(),
                threshold,
                below_peer,
                peer.left(),
                peer.right(),
                SnapGuideKind::PeerEdge,
            );
            let above_peer = peer.top() - peer_gap;
            consider(
                &mut best,
                above_peer - candidate.bottom(),
                threshold,
                above_peer,
                peer.left(),
                peer.right(),
                SnapGuideKind::PeerEdge,
            );
            consider(
                &mut best,
                peer.center_y() - candidate.center_y(),
                threshold,
                peer.center_y(),
                peer.left(),
                peer.right(),
                SnapGuideKind::PeerCenter,
            );
        }
    }

    if let Some(grid) = config.grid_size_dip
        && grid.is_finite()
        && grid > 0.0
    {
        let origin_y = work_area.top();
        let rel = candidate.top() - origin_y;
        let snapped_y = origin_y + (rel / grid).round() * grid;
        consider(
            &mut best,
            snapped_y - candidate.top(),
            threshold,
            snapped_y,
            candidate.left(),
            candidate.right(),
            SnapGuideKind::Grid,
        );
    }

    best
}
