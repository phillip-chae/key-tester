//! Animation primitives reproducing the original's motion design.
//!
//! * [`Spring`]: the physical springs `motion` used (`stiffness`/`damping`, mass 1),
//!   integrated analytically so the motion is identical at any frame rate.
//! * [`CubicBezier`] + [`tween`]: CSS transitions (`transition-colors duration-150`, …).
//! * [`Presence`]: `AnimatePresence mode="wait"` — the old child animates out before
//!   the new one animates in.
//!
//! Animations only request repaints while they are moving, so an idle app draws nothing.

use egui::{Color32, Context, Id};

/// Spring parameters. Rest thresholds follow `motion`'s defaults for the value range.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SpringConfig {
    pub stiffness: f64,
    pub damping: f64,
    /// Settled when closer than this to the target…
    pub rest_delta: f64,
    /// …and slower than this (units per second).
    pub rest_speed: f64,
}

impl SpringConfig {
    /// A spring for values in pixels (`motion`'s default rest thresholds).
    pub const fn pixels(stiffness: f64, damping: f64) -> Self {
        Self {
            stiffness,
            damping,
            rest_delta: 0.5,
            rest_speed: 2.0,
        }
    }

    /// A spring for small-range values such as opacity or scale (`motion`'s "granular"
    /// thresholds).
    pub const fn unit(stiffness: f64, damping: f64) -> Self {
        Self {
            stiffness,
            damping,
            rest_delta: 0.005,
            rest_speed: 0.01,
        }
    }
}

/// Sidebar open/close.
pub const SIDEBAR_SPRING: SpringConfig = SpringConfig::pixels(320.0, 34.0);
/// Sliding pills (nav, segmented controls).
pub const PILL_SPRING: SpringConfig = SpringConfig::pixels(500.0, 35.0);
/// Pressed keys on the keyboard visual.
pub const KEY_SPRING: SpringConfig = SpringConfig::unit(500.0, 30.0);
/// Result/state cards popping in and out.
pub const POP_SPRING: SpringConfig = SpringConfig::unit(400.0, 25.0);

/// A damped harmonic oscillator heading for `target`.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Spring {
    pub value: f64,
    pub velocity: f64,
    pub target: f64,
}

impl Spring {
    pub fn at(value: f64) -> Self {
        Self {
            value,
            velocity: 0.0,
            target: value,
        }
    }

    pub fn is_at_rest(&self, cfg: &SpringConfig) -> bool {
        (self.value - self.target).abs() <= cfg.rest_delta && self.velocity.abs() <= cfg.rest_speed
    }

    /// Advances by `dt` seconds using the closed-form solution. Snaps to the target once
    /// settled. Returns whether the spring is still moving.
    pub fn step(&mut self, dt: f64, cfg: &SpringConfig) -> bool {
        if dt > 0.0 {
            let (x, v) = solve(self.value - self.target, self.velocity, dt, cfg);
            self.value = self.target + x;
            self.velocity = v;
        }
        if self.is_at_rest(cfg) {
            self.value = self.target;
            self.velocity = 0.0;
            false
        } else {
            true
        }
    }
}

/// Displacement and velocity after `t` seconds for `x'' = -k x - c x'`.
// Single-letter names follow the usual notation for the damped oscillator.
#[allow(clippy::many_single_char_names)]
fn solve(x0: f64, v0: f64, t: f64, cfg: &SpringConfig) -> (f64, f64) {
    let k = cfg.stiffness;
    let c = cfg.damping;
    let w0 = k.sqrt();
    let zeta = c / (2.0 * w0);
    if zeta < 1.0 - 1e-9 {
        let wd = w0 * (1.0 - zeta * zeta).sqrt();
        let decay = (-zeta * w0 * t).exp();
        let a = x0;
        let b = (v0 + zeta * w0 * x0) / wd;
        let (sin, cos) = (wd * t).sin_cos();
        let x = decay * (a * cos + b * sin);
        let v = decay * ((b * wd - zeta * w0 * a) * cos - (a * wd + zeta * w0 * b) * sin);
        (x, v)
    } else if zeta > 1.0 + 1e-9 {
        let root = (zeta * zeta - 1.0).sqrt();
        let r1 = -w0 * (zeta - root);
        let r2 = -w0 * (zeta + root);
        let c1 = (v0 - r2 * x0) / (r1 - r2);
        let c2 = x0 - c1;
        let (e1, e2) = ((r1 * t).exp(), (r2 * t).exp());
        (c1 * e1 + c2 * e2, c1 * r1 * e1 + c2 * r2 * e2)
    } else {
        let decay = (-w0 * t).exp();
        let b = v0 + w0 * x0;
        let x = (x0 + b * t) * decay;
        let v = (b - w0 * (x0 + b * t)) * decay;
        (x, v)
    }
}

/// A CSS `cubic-bezier()` timing function.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CubicBezier {
    x1: f64,
    y1: f64,
    x2: f64,
    y2: f64,
}

impl CubicBezier {
    pub const fn new(x1: f64, y1: f64, x2: f64, y2: f64) -> Self {
        Self { x1, y1, x2, y2 }
    }

    /// CSS `ease`.
    pub const EASE: CubicBezier = CubicBezier::new(0.25, 0.1, 0.25, 1.0);
    /// CSS `ease-out`.
    pub const EASE_OUT: CubicBezier = CubicBezier::new(0.0, 0.0, 0.58, 1.0);
    /// The design's signature curve, `cubic-bezier(0.25, 0.8, 0.25, 1)`.
    pub const GLASS: CubicBezier = CubicBezier::new(0.25, 0.8, 0.25, 1.0);
    /// `motion`'s default opacity tween.
    pub const MOTION_EASE: CubicBezier = CubicBezier::new(0.25, 0.1, 0.35, 1.0);
    /// Tailwind's `animate-pulse` curve.
    pub const PULSE: CubicBezier = CubicBezier::new(0.4, 0.0, 0.6, 1.0);

    fn sample(a1: f64, a2: f64, t: f64) -> f64 {
        // Bernstein form with P0 = 0 and P3 = 1.
        let u = 1.0 - t;
        3.0 * u * u * t * a1 + 3.0 * u * t * t * a2 + t * t * t
    }

    fn slope(a1: f64, a2: f64, t: f64) -> f64 {
        let u = 1.0 - t;
        3.0 * u * u * a1 + 6.0 * u * t * (a2 - a1) + 3.0 * t * t * (1.0 - a2)
    }

    /// Eased progress for linear progress `x` in `0..=1`.
    pub fn eval(&self, x: f64) -> f64 {
        if x <= 0.0 {
            return 0.0;
        }
        if x >= 1.0 {
            return 1.0;
        }
        // Newton's method, falling back to bisection where the slope is flat.
        let mut t = x;
        for _ in 0..8 {
            let err = Self::sample(self.x1, self.x2, t) - x;
            if err.abs() < 1e-7 {
                return Self::sample(self.y1, self.y2, t);
            }
            let d = Self::slope(self.x1, self.x2, t);
            if d.abs() < 1e-6 {
                break;
            }
            t = (t - err / d).clamp(0.0, 1.0);
        }
        let (mut lo, mut hi) = (0.0, 1.0);
        t = x;
        for _ in 0..50 {
            let value = Self::sample(self.x1, self.x2, t);
            if (value - x).abs() < 1e-7 {
                break;
            }
            if value < x {
                lo = t;
            } else {
                hi = t;
            }
            t = f64::midpoint(lo, hi);
        }
        Self::sample(self.y1, self.y2, t)
    }
}

fn now(ctx: &Context) -> f64 {
    ctx.input(|i| i.time)
}

#[derive(Clone, Copy, Debug)]
struct SpringSlot {
    spring: Spring,
    last_time: f64,
    pass: u64,
}

/// A spring stored in egui's memory under `id`, heading for `target`.
///
/// On first use it starts at `initial` (or at the target if `None`, like
/// `initial={false}`). Call at most once per frame per id.
pub fn spring(ctx: &Context, id: Id, target: f32, initial: Option<f32>, cfg: &SpringConfig) -> f32 {
    let time = now(ctx);
    let pass = ctx.cumulative_pass_nr();
    let start = f64::from(initial.unwrap_or(target));
    let mut slot = ctx
        .data(|d| d.get_temp::<SpringSlot>(id))
        .unwrap_or(SpringSlot {
            spring: Spring::at(start),
            last_time: time,
            pass,
        });
    if slot.pass == pass {
        // Already advanced this frame (or just created).
        if slot.spring.target.to_bits() == f64::from(target).to_bits() {
            return slot.spring.value as f32;
        }
    }
    let was_resting = slot.spring.is_at_rest(cfg);
    slot.spring.target = f64::from(target);
    // A spring that was at rest starts moving now, not when it last moved.
    let dt = if was_resting {
        0.0
    } else {
        (time - slot.last_time).clamp(0.0, 0.25)
    };
    let moving = slot.spring.step(dt, cfg);
    slot.last_time = time;
    slot.pass = pass;
    ctx.data_mut(|d| d.insert_temp(id, slot));
    if moving {
        ctx.request_repaint();
    }
    slot.spring.value as f32
}

#[derive(Clone, Copy, Debug)]
struct TweenSlot {
    from: [f32; 4],
    to: [f32; 4],
    start: f64,
}

fn tween_channels(
    ctx: &Context,
    id: Id,
    target: [f32; 4],
    seconds: f64,
    easing: CubicBezier,
) -> [f32; 4] {
    let time = now(ctx);
    let mut slot = ctx
        .data(|d| d.get_temp::<TweenSlot>(id))
        .unwrap_or(TweenSlot {
            from: target,
            to: target,
            start: f64::NEG_INFINITY,
        });
    let progress = |slot: &TweenSlot| ((time - slot.start) / seconds).clamp(0.0, 1.0);
    let current = |slot: &TweenSlot| {
        let e = easing.eval(progress(slot)) as f32;
        std::array::from_fn(|i| slot.from[i] + (slot.to[i] - slot.from[i]) * e)
    };
    if slot.to.map(f32::to_bits) != target.map(f32::to_bits) {
        // Like a CSS transition: restart from wherever the value is right now.
        slot = TweenSlot {
            from: current(&slot),
            to: target,
            start: time,
        };
        ctx.data_mut(|d| d.insert_temp(id, slot));
    }
    let value = current(&slot);
    if progress(&slot) < 1.0 {
        ctx.request_repaint();
    }
    value
}

/// A CSS-transition-like scalar: eases to `target` over `seconds` whenever it changes.
pub fn tween(ctx: &Context, id: Id, target: f32, seconds: f64, easing: CubicBezier) -> f32 {
    tween_channels(ctx, id, [target, 0.0, 0.0, 0.0], seconds, easing)[0]
}

/// A colour transition (`transition-colors`), interpolated in gamma space like CSS.
pub fn tween_color(
    ctx: &Context,
    id: Id,
    target: Color32,
    seconds: f64,
    easing: CubicBezier,
) -> Color32 {
    let rgba = target.to_srgba_unmultiplied().map(f32::from);
    let [red, green, blue, alpha] = tween_channels(ctx, id, rgba, seconds, easing);
    let channel = |v: f32| v.round().clamp(0.0, 255.0) as u8;
    Color32::from_rgba_unmultiplied(channel(red), channel(green), channel(blue), channel(alpha))
}

/// How a [`Presence`] child enters and leaves.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum PresenceMotion {
    /// `initial={{opacity: 0, scale}}`, `exit={{opacity: 0, scale}}` with a spring.
    Pop {
        scale_from: f32,
        spring: SpringConfig,
    },
    /// `initial={{opacity: 0}}` with the default opacity tween; leaves instantly.
    Fade,
    /// Opacity and vertical offset tweens for both directions (page transitions).
    Slide {
        seconds: f64,
        easing: CubicBezier,
        enter_dy: f32,
        exit_dy: f32,
    },
}

/// What to draw for the currently shown child.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Visibility {
    pub opacity: f32,
    pub scale: f32,
    pub dy: f32,
}

impl Visibility {
    pub const FULL: Visibility = Visibility {
        opacity: 1.0,
        scale: 1.0,
        dy: 0.0,
    };
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum PresencePhase {
    Entering,
    Exiting,
}

/// `AnimatePresence mode="wait"` for children identified by `K`.
#[derive(Clone, Debug)]
pub struct Presence<K> {
    shown: K,
    phase: PresencePhase,
    /// Normalized visibility for spring motions: 0 hidden, 1 shown.
    spring: Spring,
    /// Start time of the current tween phase.
    phase_start: f64,
    last_time: f64,
}

impl<K: Copy + PartialEq> Presence<K> {
    /// Starts fully shown (the first render of `AnimatePresence` doesn't animate in).
    pub fn new(shown: K) -> Self {
        Self {
            shown,
            phase: PresencePhase::Entering,
            spring: Spring::at(1.0),
            phase_start: f64::NEG_INFINITY,
            last_time: f64::NEG_INFINITY,
        }
    }

    pub fn shown(&self) -> K {
        self.shown
    }

    /// Moves towards showing `target` and returns the child to draw now and how.
    pub fn update(
        &mut self,
        ctx: &Context,
        target: K,
        motion: impl Fn(K) -> PresenceMotion,
    ) -> (K, Visibility) {
        let time = now(ctx);
        let dt = (time - self.last_time).clamp(0.0, 0.25);
        self.last_time = time;

        if target != self.shown && self.phase == PresencePhase::Entering {
            self.phase = PresencePhase::Exiting;
            self.phase_start = time;
            self.spring.target = 0.0;
        } else if target == self.shown && self.phase == PresencePhase::Exiting {
            // Changed back before the exit finished: animate back in.
            self.phase = PresencePhase::Entering;
            self.phase_start = time - self.tween_elapsed_equivalent(motion(self.shown));
            self.spring.target = 1.0;
        }

        let mut visibility = self.advance(time, dt, motion(self.shown));
        if self.phase == PresencePhase::Exiting && visibility.is_none() {
            // Exit finished: swap in the new child and start its entrance.
            self.shown = target;
            self.phase = PresencePhase::Entering;
            self.phase_start = time;
            self.spring = Spring {
                value: 0.0,
                velocity: 0.0,
                target: 1.0,
            };
            visibility = self.advance(time, 0.0, motion(self.shown));
        }
        let visibility = visibility.unwrap_or(Visibility::FULL);
        if visibility != Visibility::FULL || self.phase == PresencePhase::Exiting {
            ctx.request_repaint();
        }
        (self.shown, visibility)
    }

    /// For reversing a tween exit: how far into an entrance the current opacity is.
    fn tween_elapsed_equivalent(&self, motion: PresenceMotion) -> f64 {
        match motion {
            PresenceMotion::Slide { seconds, .. } => {
                let exit_progress = ((self.last_time - self.phase_start) / seconds).clamp(0.0, 1.0);
                (1.0 - exit_progress) * seconds
            }
            _ => 0.0,
        }
    }

    /// Visibility of the shown child, or `None` once an exit has completed.
    fn advance(&mut self, time: f64, dt: f64, motion: PresenceMotion) -> Option<Visibility> {
        let elapsed = time - self.phase_start;
        match (motion, self.phase) {
            (PresenceMotion::Pop { scale_from, spring }, phase) => {
                let moving = self.spring.step(dt, &spring);
                if phase == PresencePhase::Exiting && !moving {
                    return None;
                }
                let v = self.spring.value as f32;
                Some(Visibility {
                    opacity: v.clamp(0.0, 1.0),
                    scale: scale_from + (1.0 - scale_from) * v,
                    dy: 0.0,
                })
            }
            (PresenceMotion::Fade, PresencePhase::Exiting) => None,
            (PresenceMotion::Fade, PresencePhase::Entering) => {
                let p = CubicBezier::MOTION_EASE.eval(elapsed / 0.3) as f32;
                Some(Visibility {
                    opacity: p,
                    ..Visibility::FULL
                })
            }
            (
                PresenceMotion::Slide {
                    seconds,
                    easing,
                    enter_dy,
                    exit_dy,
                },
                phase,
            ) => {
                let linear = elapsed / seconds;
                let p = easing.eval(linear) as f32;
                match phase {
                    PresencePhase::Entering => Some(Visibility {
                        opacity: p,
                        scale: 1.0,
                        dy: enter_dy * (1.0 - p),
                    }),
                    PresencePhase::Exiting if linear >= 1.0 => None,
                    PresencePhase::Exiting => Some(Visibility {
                        opacity: 1.0 - p,
                        scale: 1.0,
                        dy: exit_dy * p,
                    }),
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spring_settles_on_target_independent_of_step_size() {
        let cfg = SpringConfig::pixels(320.0, 34.0);
        let simulate = |dt: f64| {
            let mut s = Spring::at(0.0);
            s.target = 256.0;
            let mut t = 0.0;
            let mut at_100ms = 0.0;
            while s.step(dt, &cfg) {
                t += dt;
                if (t - 0.1).abs() < dt / 2.0 {
                    at_100ms = s.value;
                }
                assert!(t < 5.0, "never settled");
            }
            (t, at_100ms, s.value)
        };
        let (t60, mid60, end60) = simulate(1.0 / 60.0);
        let (t240, mid240, end240) = simulate(1.0 / 240.0);
        assert!((end60 - 256.0).abs() < f64::EPSILON && (end240 - 256.0).abs() < f64::EPSILON);
        assert!((mid60 - mid240).abs() < 1e-6, "{mid60} vs {mid240}");
        assert!((t60 - t240).abs() < 0.02);
        // Nearly critically damped: settles in well under a second.
        assert!(t60 < 0.6, "{t60}");
    }

    #[test]
    fn underdamped_spring_overshoots() {
        let cfg = SpringConfig::unit(400.0, 25.0);
        let mut s = Spring::at(0.0);
        s.target = 1.0;
        let mut peak: f64 = 0.0;
        while s.step(1.0 / 120.0, &cfg) {
            peak = peak.max(s.value);
        }
        assert!(peak > 1.05, "{peak}");
    }

    #[test]
    fn overdamped_and_critical_branches_converge() {
        for damping in [40.0, 80.0] {
            let cfg = SpringConfig::unit(400.0, damping);
            let mut s = Spring::at(1.0);
            s.target = 0.0;
            let mut steps = 0;
            while s.step(1.0 / 60.0, &cfg) {
                steps += 1;
                assert!(s.value >= -1e-9, "no overshoot when damping >= critical");
                assert!(steps < 1000);
            }
        }
    }

    #[test]
    fn cubic_bezier_matches_css_reference_points() {
        assert!((CubicBezier::EASE.eval(0.5) - 0.802_403_388).abs() < 1e-6);
        // Reference values from WebKit's `UnitBezier` solver.
        assert!((CubicBezier::EASE_OUT.eval(0.5) - 0.684_643_187).abs() < 1e-6);
        assert!((CubicBezier::GLASS.eval(0.5) - 0.934_999_726).abs() < 1e-6);
        let linear = CubicBezier::new(0.0, 0.0, 1.0, 1.0);
        for x in [0.0, 0.1, 0.33, 0.9, 1.0] {
            assert!((linear.eval(x) - x).abs() < 1e-6);
        }
        assert!((CubicBezier::GLASS.eval(1.5) - 1.0).abs() < f64::EPSILON);
    }
}
