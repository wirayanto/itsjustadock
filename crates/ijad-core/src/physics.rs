//! Analytical damped harmonic spring solver and cubic-bezier easing curves.
//!
//! Uses exact closed-form integration across underdamped, critically damped,
//! and overdamped regimes so animations remain unconditionally stable and
//! frame-rate independent from 30 Hz hitches up to 144+ Hz VSync.

use serde::{Deserialize, Serialize};

/// Default position settling threshold in DIPs (`TECHNICAL_DESIGN.md` Section 3).
pub const DEFAULT_SETTLE_POSITION_EPSILON: f32 = 0.05;

/// Default velocity settling threshold in DIPs/sec.
pub const DEFAULT_SETTLE_VELOCITY_EPSILON: f32 = 0.05;

/// Physical parameters of a 1D damped spring (`m*x'' + c*x' + k*(x - target) = 0`).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct SpringConfig {
    /// Spring stiffness `k` (must be `> 0.0`).
    pub stiffness: f32,
    /// Viscous damping coefficient `c` (`>= 0.0`).
    pub damping: f32,
    /// Oscillator mass `m` (must be `> 0.0`, default `1.0`).
    pub mass: f32,
    /// Maximum position delta from target considered settled.
    pub settle_position_epsilon: f32,
    /// Maximum velocity magnitude considered settled.
    pub settle_velocity_epsilon: f32,
}

impl Default for SpringConfig {
    fn default() -> Self {
        Self::ADWAITA_CRITICALLY_DAMPED
    }
}

impl SpringConfig {
    /// `Glass` flavour magnification spring (`RESEARCH.md` Topic 107).
    pub const GLASS_MAGNIFICATION: Self = Self {
        stiffness: 380.0,
        damping: 28.0,
        mass: 1.0,
        settle_position_epsilon: DEFAULT_SETTLE_POSITION_EPSILON,
        settle_velocity_epsilon: DEFAULT_SETTLE_VELOCITY_EPSILON,
    };

    /// `Glass` flavour icon launch bounce spring (`RESEARCH.md` Topic 107).
    pub const GLASS_BOUNCE: Self = Self {
        stiffness: 260.0,
        damping: 22.0,
        mass: 1.0,
        settle_position_epsilon: DEFAULT_SETTLE_POSITION_EPSILON,
        settle_velocity_epsilon: DEFAULT_SETTLE_VELOCITY_EPSILON,
    };

    /// `Adwaita` flavour critically damped calm spring (`RESEARCH.md` Topic 107).
    pub const ADWAITA_CRITICALLY_DAMPED: Self = Self {
        stiffness: 420.0,
        damping: 41.0,
        mass: 1.0,
        settle_position_epsilon: DEFAULT_SETTLE_POSITION_EPSILON,
        settle_velocity_epsilon: DEFAULT_SETTLE_VELOCITY_EPSILON,
    };

    /// Constructs a custom spring with default settling epsilons.
    #[must_use]
    pub const fn new(stiffness: f32, damping: f32, mass: f32) -> Self {
        Self {
            stiffness,
            damping,
            mass,
            settle_position_epsilon: DEFAULT_SETTLE_POSITION_EPSILON,
            settle_velocity_epsilon: DEFAULT_SETTLE_VELOCITY_EPSILON,
        }
    }

    /// Constructs an exact critically damped spring (`zeta = 1.0`) for `stiffness` and `mass`.
    #[must_use]
    pub fn critically_damped(stiffness: f32, mass: f32) -> Self {
        let k = sanitize_positive(stiffness, 1.0);
        let m = sanitize_positive(mass, 1.0);
        let c = 2.0 * (k * m).sqrt();
        Self::new(k, c, m)
    }

    /// Computes the dimensionless damping ratio `zeta = c / (2 * sqrt(k * m))`.
    ///
    /// - `< 1.0`: underdamped (oscillatory / playful bounce)
    /// - `== 1.0`: critically damped (fastest settle without overshoot)
    /// - `> 1.0`: overdamped (slow approach without overshoot)
    #[must_use]
    pub fn damping_ratio(self) -> f32 {
        let k = sanitize_positive(self.stiffness, 1.0);
        let m = sanitize_positive(self.mass, 1.0);
        let c = sanitize_non_negative(self.damping);
        c / (2.0 * (k * m).sqrt())
    }
}

/// Mutable state of a 1D damped spring oscillator.
#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
pub struct SpringState {
    /// Current position (DIPs or normalized scalar).
    pub position: f32,
    /// Current velocity (units/sec).
    pub velocity: f32,
    /// Equilibrium target position.
    pub target: f32,
}

impl SpringState {
    /// Creates a spring initially at rest at `initial_position`.
    #[must_use]
    pub fn at_rest(initial_position: f32) -> Self {
        let p = sanitize_finite(initial_position);
        Self {
            position: p,
            velocity: 0.0,
            target: p,
        }
    }

    /// Creates a spring with explicit position, velocity, and target.
    #[must_use]
    pub fn new(position: f32, velocity: f32, target: f32) -> Self {
        Self {
            position: sanitize_finite(position),
            velocity: sanitize_finite(velocity),
            target: sanitize_finite(target),
        }
    }

    /// Updates the target equilibrium value (clamping non-finite inputs to current target).
    pub fn set_target(&mut self, target: f32) {
        if target.is_finite() {
            self.target = target;
        }
    }

    /// Immediately snaps position to `target` and zeroes velocity.
    pub fn snap_to_target(&mut self) {
        self.position = self.target;
        self.velocity = 0.0;
    }

    /// Returns `true` if both position delta and velocity are within settling bounds.
    #[must_use]
    pub fn is_settled(&self, config: &SpringConfig) -> bool {
        let pos_eps = sanitize_non_negative(config.settle_position_epsilon);
        let vel_eps = sanitize_non_negative(config.settle_velocity_epsilon);
        (self.position - self.target).abs() <= pos_eps && self.velocity.abs() <= vel_eps
    }

    /// Advances the spring by `dt_secs` seconds.
    ///
    /// Returns `true` if the spring is still animating and requires another
    /// VSync frame, or `false` once settled (at which point `position == target`
    /// and `velocity == 0.0` so the event loop can return to `0%` CPU sleep).
    pub fn step(&mut self, dt_secs: f32, config: &SpringConfig) -> bool {
        self.step_with_motion(dt_secs, config, false)
    }

    /// Advances the spring while honoring the Windows OS **Reduced Motion**
    /// preference (`reduced_motion = true` snaps cleanly to target immediately).
    pub fn step_with_motion(
        &mut self,
        dt_secs: f32,
        config: &SpringConfig,
        reduced_motion: bool,
    ) -> bool {
        if reduced_motion {
            self.snap_to_target();
            return false;
        }

        if !dt_secs.is_finite() || dt_secs <= 0.0 {
            return !self.is_settled(config);
        }

        let dt = f64::from(dt_secs);
        let k = f64::from(sanitize_positive(config.stiffness, 1.0));
        let m = f64::from(sanitize_positive(config.mass, 1.0));
        let c = f64::from(sanitize_non_negative(config.damping));

        let target = f64::from(sanitize_finite(self.target));
        let x0 = f64::from(sanitize_finite(self.position)) - target;
        let v0 = f64::from(sanitize_finite(self.velocity));

        let omega0 = (k / m).sqrt();
        let zeta = c / (2.0 * (k * m).sqrt());

        let (x_next, v_next) = if (zeta - 1.0).abs() < 1.0e-5 {
            // Critically damped: x(t) = (A + B*t) * exp(-w0*t)
            let decay = (-omega0 * dt).exp();
            let a = x0;
            let b = v0 + omega0 * x0;
            let x = (a + b * dt) * decay;
            let v = (b - omega0 * (a + b * dt)) * decay;
            (x, v)
        } else if zeta < 1.0 {
            // Underdamped: x(t) = exp(-zeta*w0*t) * (A*cos(wd*t) + B*sin(wd*t))
            let wd = omega0 * (1.0 - zeta * zeta).sqrt();
            let decay = (-zeta * omega0 * dt).exp();
            let a = x0;
            let b = (v0 + zeta * omega0 * x0) / wd;
            let (sin_wt, cos_wt) = (wd * dt).sin_cos();
            let x = decay * (a * cos_wt + b * sin_wt);
            let v = decay
                * ((-zeta * omega0 * a + wd * b) * cos_wt + (-zeta * omega0 * b - wd * a) * sin_wt);
            (x, v)
        } else {
            // Overdamped: x(t) = c1*exp(r1*t) + c2*exp(r2*t)
            let root = omega0 * (zeta * zeta - 1.0).sqrt();
            let r1 = -omega0 * zeta + root;
            let r2 = -omega0 * zeta - root;
            let c1 = (v0 - r2 * x0) / (r1 - r2);
            let c2 = x0 - c1;
            let e1 = (r1 * dt).exp();
            let e2 = (r2 * dt).exp();
            let x = c1 * e1 + c2 * e2;
            let v = c1 * r1 * e1 + c2 * r2 * e2;
            (x, v)
        };

        self.position = sanitize_finite((target + x_next) as f32);
        self.velocity = sanitize_finite(v_next as f32);

        if self.is_settled(config) {
            self.snap_to_target();
            false
        } else {
            true
        }
    }
}

/// Unit cubic-bezier easing curve `(0, 0) -> (x1, y1) -> (x2, y2) -> (1, 1)`.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct CubicBezier {
    /// First control point X (`0.0..=1.0`).
    pub x1: f32,
    /// First control point Y.
    pub y1: f32,
    /// Second control point X (`0.0..=1.0`).
    pub x2: f32,
    /// Second control point Y.
    pub y2: f32,
}

impl CubicBezier {
    /// `Fluent` fast exponential decelerate (`cubic-bezier(0, 0, 0, 1)`).
    pub const FLUENT_DECELERATE: Self = Self::new(0.0, 0.0, 0.0, 1.0);

    /// `Breeze` crisp decelerate (`cubic-bezier(0.1, 0.9, 0.2, 1)`).
    pub const BREEZE_DECELERATE: Self = Self::new(0.1, 0.9, 0.2, 1.0);

    /// Linear interpolation curve.
    pub const LINEAR: Self = Self::new(0.0, 0.0, 1.0, 1.0);

    /// Creates a cubic-bezier easing curve.
    #[must_use]
    pub const fn new(x1: f32, y1: f32, x2: f32, y2: f32) -> Self {
        Self { x1, y1, x2, y2 }
    }

    /// Evaluates eased progress `y(x)` for normalized time `progress` in `0.0..=1.0`.
    #[must_use]
    pub fn sample(self, progress: f32) -> f32 {
        if !progress.is_finite() || progress <= 0.0 {
            return 0.0;
        }
        if progress >= 1.0 {
            return 1.0;
        }

        let target_x = f64::from(progress);
        let x1 = f64::from(self.x1.clamp(0.0, 1.0));
        let x2 = f64::from(self.x2.clamp(0.0, 1.0));
        let y1 = f64::from(sanitize_finite(self.y1));
        let y2 = f64::from(sanitize_finite(self.y2));

        // Solve B_x(u) = target_x via Newton-Raphson with bracketed bisection fallback.
        let mut lo = 0.0_f64;
        let mut hi = 1.0_f64;
        let mut u = target_x;

        for _ in 0..8 {
            let x = eval_bezier(u, x1, x2);
            let err = x - target_x;
            if err.abs() < 1.0e-6 {
                return eval_bezier(u, y1, y2) as f32;
            }
            if err < 0.0 {
                lo = u;
            } else {
                hi = u;
            }
            let dx = eval_bezier_deriv(u, x1, x2);
            if dx.abs() < 1.0e-6 {
                break;
            }
            let next = u - err / dx;
            if next <= lo || next >= hi {
                u = 0.5 * (lo + hi);
            } else {
                u = next;
            }
        }

        // Guaranteed-convergent bisection refinement.
        for _ in 0..20 {
            let x = eval_bezier(u, x1, x2);
            let err = x - target_x;
            if err.abs() < 1.0e-6 {
                break;
            }
            if err < 0.0 {
                lo = u;
            } else {
                hi = u;
            }
            u = 0.5 * (lo + hi);
        }

        eval_bezier(u, y1, y2) as f32
    }
}

fn eval_bezier(u: f64, p1: f64, p2: f64) -> f64 {
    let inv = 1.0 - u;
    3.0 * inv * inv * u * p1 + 3.0 * inv * u * u * p2 + u * u * u
}

fn eval_bezier_deriv(u: f64, p1: f64, p2: f64) -> f64 {
    let inv = 1.0 - u;
    3.0 * inv * inv * p1 + 6.0 * inv * u * (p2 - p1) + 3.0 * u * u * (1.0 - p2)
}

fn sanitize_finite(v: f32) -> f32 {
    if v.is_finite() { v } else { 0.0 }
}

fn sanitize_non_negative(v: f32) -> f32 {
    if v.is_finite() { v.max(0.0) } else { 0.0 }
}

fn sanitize_positive(v: f32, fallback: f32) -> f32 {
    if v.is_finite() && v > 0.0 {
        v
    } else {
        fallback
    }
}
