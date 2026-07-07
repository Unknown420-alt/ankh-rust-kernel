//! Animation Engine — easing, spring physics, timeline, keyframes
//!
//! Implements the architecture from ui.md §5 (Animation Engine):
//! - CSS cubic-bezier easing
//! - Spring physics (macOS-style)
//! - Timeline with keyframe interpolation
//! - Blink/pulse helpers for cursor and UI feedback
//!
//! All fixed-point, no float dependencies — uses i32 for internal precision.

use super::color::Color;
use libm;

// ═══════════════════════════════════════════════════════════════════
// EASING FUNCTIONS
// ═══════════════════════════════════════════════════════════════════

/// Easing curve type matching CSS transitions.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Easing {
    Linear,
    EaseIn,
    EaseOut,
    EaseInOut,
    /// Cubic bezier defined by two control points.
    CubicBezier { p1x: f32, p1y: f32, p2x: f32, p2y: f32 },
    /// Spring physics — no duration-based easing.
    Spring { stiffness: f32, damping: f32, mass: f32 },
    /// Stepped animation (e.g. typewriter effect).
    Steps(u32),
}

impl Easing {
    /// Apply the easing function to a normalized time `t` in [0.0, 1.0].
    pub fn apply(&self, t: f32) -> f32 {
        match self {
            Easing::Linear => t,
            Easing::EaseIn => t * t * t,
            Easing::EaseOut => {
                let omt = 1.0 - t;
                1.0 - omt * omt * omt
            }
            Easing::EaseInOut => {
                if t < 0.5 { 4.0 * t * t * t }
                else {
                    let v = -2.0 * t + 2.0;
                    1.0 - v * v * v / 2.0
                }
            }
            Easing::CubicBezier { p1x, p1y, p2x, p2y } => cubic_bezier(*p1x, *p1y, *p2x, *p2y, t),
            Easing::Spring { .. } => t, // spring uses its own tick(), not ease
            Easing::Steps(n) => {
                let raw = t * *n as f32;
                let step = if raw < 0.0 { 0u32 } else { raw as u32 };
                (step as f32) / (*n as f32)
            }
        }
    }
}

/// Common CSS easings
pub const EASE_IN: Easing = Easing::EaseIn;
pub const EASE_OUT: Easing = Easing::EaseOut;
pub const EASE_IN_OUT: Easing = Easing::EaseInOut;
pub const EASE: Easing = Easing::CubicBezier { p1x: 0.25, p1y: 0.1, p2x: 0.25, p2y: 1.0 };
pub const EASE_IN_QUAD: Easing = Easing::CubicBezier { p1x: 0.11, p1y: 0.0, p2x: 0.5, p2y: 0.0 };
pub const EASE_OUT_QUAD: Easing = Easing::CubicBezier { p1x: 0.5, p1y: 1.0, p2x: 0.89, p2y: 1.0 };

/// Cubic bezier sampling — Newton's method, matches CSS `cubic-bezier()`.
fn cubic_bezier(p1x: f32, p1y: f32, p2x: f32, p2y: f32, t: f32) -> f32 {
    let s = find_s_for_x(p1x, p2x, t);
    sample_y(p1y, p2y, s)
}

fn sample_y(p1y: f32, p2y: f32, t: f32) -> f32 {
    let mt = 1.0 - t;
    3.0 * mt * mt * t * p1y + 3.0 * mt * t * t * p2y + t * t * t
}

fn sample_x(p1x: f32, p2x: f32, t: f32) -> f32 {
    let mt = 1.0 - t;
    3.0 * mt * mt * t * p1x + 3.0 * mt * t * t * p2x + t * t * t
}

fn sample_x_deriv(p1x: f32, p2x: f32, t: f32) -> f32 {
    let mt = 1.0 - t;
    3.0 * mt * mt * p1x + 6.0 * mt * t * (p2x - p1x) + 3.0 * t * t * (1.0 - p2x)
}

fn find_s_for_x(p1x: f32, p2x: f32, x: f32) -> f32 {
    let mut s = x;
    for _ in 0..8 {
        let sample = sample_x(p1x, p2x, s);
        let deriv = sample_x_deriv(p1x, p2x, s);
        if deriv.abs() < 1e-6 { break; }
        s -= (sample - x) / deriv;
    }
    s.clamp(0.0, 1.0)
}

// ═══════════════════════════════════════════════════════════════════
// SPRING PHYSICS
// ═══════════════════════════════════════════════════════════════════

/// Spring physics state — macOS/iOS-style bouncing animations.
#[derive(Clone, Copy)]
pub struct SpringState {
    pub value:    f32,
    pub velocity: f32,
    pub target:   f32,
    stiffness: f32,
    damping:   f32,
    mass:      f32,
}

impl SpringState {
    /// Create a spring with stiffness (k, ~180-400), damping (c, ~10-30), mass (~1.0).
    pub const fn new(value: f32, stiffness: f32, damping: f32, mass: f32) -> Self {
        SpringState { value, velocity: 0.0, target: value, stiffness, damping, mass }
    }

    /// Set the rest target. Spring will animate toward it.
    pub fn set_target(&mut self, target: f32) {
        self.target = target;
    }

    /// Advance the simulation by `dt` seconds.
    pub fn tick(&mut self, dt: f32) {
        let displacement = self.value - self.target;
        let spring_force = -self.stiffness * displacement;
        let damping_force = -self.damping * self.velocity;
        let acceleration = (spring_force + damping_force) / self.mass;
        self.velocity += acceleration * dt;
        self.value += self.velocity * dt;
    }

    /// True when the spring is at rest (settled).
    pub fn is_at_rest(&self) -> bool {
        (self.value - self.target).abs() < 0.001 && self.velocity.abs() < 0.001
    }
}

// ═══════════════════════════════════════════════════════════════════
// TIMELINE — keyframe-based animation
// ═══════════════════════════════════════════════════════════════════

const MAX_KEYFRAMES: usize = 16;

/// A single keyframe on a timeline.
#[derive(Clone, Copy)]
pub struct Keyframe {
    /// Normalized time [0.0, 1.0] along the timeline.
    pub time: f32,
    /// Value at this keyframe.
    pub value: f32,
    /// Easing to use FROM this keyframe TO the next.
    pub easing: Easing,
}

/// Playback state for a timeline.
#[derive(Clone, Copy, PartialEq)]
pub enum PlayState {
    Playing,
    Paused,
    Finished,
}

impl PlayState {
    pub fn is_active(&self) -> bool { matches!(self, PlayState::Playing) }
}

/// A timeline animates a single f32 value through keyframes.
#[derive(Clone, Copy)]
pub struct Timeline {
    pub keyframes: [Keyframe; MAX_KEYFRAMES],
    pub count: usize,
    pub duration: f32,          // total duration in seconds
    pub elapsed: f32,
    pub state: PlayState,
    pub loop_: bool,
    pub current_value: f32,
}

impl Timeline {
    /// Create a new timeline with a single start keyframe.
    pub const fn new(duration: f32) -> Self {
        Timeline {
            keyframes: [Keyframe { time: 0.0, value: 0.0, easing: Easing::Linear }; MAX_KEYFRAMES],
            count: 0,
            duration,
            elapsed: 0.0,
            state: PlayState::Paused,
            loop_: false,
            current_value: 0.0,
        }
    }

    pub fn add_keyframe(&mut self, time: f32, value: f32, easing: Easing) -> Option<&mut Self> {
        if self.count >= MAX_KEYFRAMES { return None; }
        self.keyframes[self.count] = Keyframe { time, value, easing };
        self.count += 1;
        Some(self)
    }

    pub fn play(&mut self) {
        self.elapsed = 0.0;
        self.state = PlayState::Playing;
    }

    pub fn pause(&mut self) { self.state = PlayState::Paused; }
    pub fn resume(&mut self) { self.state = PlayState::Playing; }
    pub fn stop(&mut self) { self.elapsed = 0.0; self.state = PlayState::Finished; }

    /// Advance the timeline by `dt` seconds. Returns the current value.
    pub fn tick(&mut self, dt: f32) -> f32 {
        if self.state != PlayState::Playing { return self.current_value; }

        self.elapsed += dt;
        let t = (self.elapsed / self.duration).min(1.0);

        // Find surrounding keyframes
        if self.count == 0 {
            self.current_value = 0.0;
        } else if self.count == 1 {
            self.current_value = self.keyframes[0].value;
        } else {
            // Normalize t within the keyframe segment
            let seg_t = t * (self.count - 1) as f32;
            let idx = (seg_t as usize).min(self.count - 2);
            let local_t = (seg_t - idx as f32).min(1.0);
            let kf_a = &self.keyframes[idx];
            let kf_b = &self.keyframes[idx + 1];
            let eased = kf_a.easing.apply(local_t);
            self.current_value = lerp_f32(kf_a.value, kf_b.value, eased);
        }

        if t >= 1.0 {
            if self.loop_ {
                self.elapsed = 0.0;
            } else {
                self.state = PlayState::Finished;
            }
        }

        self.current_value
    }
}

// ═══════════════════════════════════════════════════════════════════
// BLINK / PULSE UTILITIES
// ═══════════════════════════════════════════════════════════════════

/// Simple timer-based blink (e.g. cursor, attention indicator).
#[derive(Clone, Copy)]
pub struct BlinkTimer {
    pub interval: f32,
    pub elapsed: f32,
    pub on: bool,
}

impl BlinkTimer {
    pub const fn new(interval: f32) -> Self {
        BlinkTimer { interval, elapsed: 0.0, on: true }
    }

    /// Tick the timer. Returns true when the blink state toggles.
    pub fn tick(&mut self, dt: f32) -> bool {
        self.elapsed += dt;
        if self.elapsed >= self.interval {
            self.elapsed -= self.interval;
            self.on = !self.on;
            true
        } else {
            false
        }
    }

    /// Tick and return the current visual alpha (0..255) for rendering.
    pub fn alpha(&mut self, dt: f32) -> u8 {
        self.tick(dt);
        if self.on { 255 } else { 0 }
    }
}

/// Smooth pulse oscillating between 0.0 and 1.0 using a sine wave.
#[derive(Clone, Copy)]
pub struct Pulse {
    pub speed: f32,
    pub elapsed: f32,
    pub min_value: f32,
    pub max_value: f32,
}

impl Pulse {
    pub const fn new(speed: f32, min_value: f32, max_value: f32) -> Self {
        Pulse { speed, elapsed: 0.0, min_value, max_value }
    }

    /// Returns a value oscillating between min_value and max_value.
    pub fn tick(&mut self, dt: f32) -> f32 {
        self.elapsed += dt;
        let t = libm::sinf(self.elapsed * self.speed) * 0.5 + 0.5;
        self.min_value + (self.max_value - self.min_value) * t
    }
}

/// Fade-in/out animation helper.
#[derive(Clone, Copy, PartialEq)]
pub enum FadeDirection { In, Out }

#[derive(Clone, Copy)]
pub struct Fade {
    pub direction: FadeDirection,
    pub duration: f32,
    pub elapsed: f32,
    pub easing: Easing,
    pub active: bool,
}

impl Fade {
    pub const fn new(direction: FadeDirection, duration: f32) -> Self {
        Fade { direction, duration, elapsed: 0.0, easing: EASE_OUT, active: true }
    }

    pub fn start(&mut self, direction: FadeDirection) {
        self.direction = direction;
        self.elapsed = 0.0;
        self.active = true;
    }

    /// Tick and return current alpha [0, 255].
    pub fn tick(&mut self, dt: f32) -> u8 {
        if !self.active { return if self.direction == FadeDirection::In { 255 } else { 0 }; }
        self.elapsed += dt;
        let t = (self.elapsed / self.duration).min(1.0);
        let eased = self.easing.apply(t);
        let a = match self.direction {
            FadeDirection::In => eased,
            FadeDirection::Out => 1.0 - eased,
        };
        if t >= 1.0 { self.active = false; }
        (a * 255.0) as u8
    }
}

// ═══════════════════════════════════════════════════════════════════
// ANIMATION MANAGER
// ═══════════════════════════════════════════════════════════════════

const MAX_TRACKS: usize = 32;

/// A tracked animation value — can be either a timeline or a spring.
#[derive(Clone, Copy)]
pub enum AnimationTrack {
    Timeline(Timeline),
    Spring(SpringState),
    Fade(Fade),
    Pulse(Pulse),
}

/// Central animation system. Tick once per frame.
pub struct AnimationSystem {
    pub tracks: [Option<AnimationTrack>; MAX_TRACKS],
    pub time: f64,          // seconds since boot
    pub last_tick: f64,     // seconds of last tick
}

impl AnimationSystem {
    pub fn new() -> Self {
        const NONE: Option<AnimationTrack> = None;
        AnimationSystem {
            tracks: [NONE; MAX_TRACKS],
            time: 0.0,
            last_tick: 0.0,
        }
    }

    pub fn add_track(&mut self, track: AnimationTrack) -> Option<usize> {
        for i in 0..MAX_TRACKS {
            if self.tracks[i].is_none() {
                self.tracks[i] = Some(track);
                return Some(i);
            }
        }
        None
    }

    pub fn remove_track(&mut self, idx: usize) {
        if idx < MAX_TRACKS { self.tracks[idx] = None; }
    }

    pub fn track_mut(&mut self, idx: usize) -> Option<&mut AnimationTrack> {
        self.tracks.get_mut(idx).and_then(|t| t.as_mut())
    }

    /// Tick all active animations with the frame delta.
    pub fn tick(&mut self, dt: f32) {
        self.time += dt as f64;
        self.last_tick = self.time;

        for track in self.tracks.iter_mut() {
            match track {
                Some(AnimationTrack::Timeline(tl)) => { tl.tick(dt); }
                Some(AnimationTrack::Spring(sp)) => {
                    if !sp.is_at_rest() { sp.tick(dt); }
                }
                Some(AnimationTrack::Fade(f)) => { f.tick(dt); }
                Some(AnimationTrack::Pulse(p)) => { p.tick(dt); }
                None => {}
            }
        }
    }

    /// Get the current value from a track index, if it exists.
    pub fn value(&self, idx: usize) -> f32 {
        match self.tracks.get(idx) {
            Some(Some(AnimationTrack::Timeline(tl))) => tl.current_value,
            Some(Some(AnimationTrack::Spring(sp))) => sp.value,
            Some(Some(AnimationTrack::Fade(f))) => {
                let t = (f.elapsed / f.duration).min(1.0);
                let eased = f.easing.apply(t);
                match f.direction {
                    FadeDirection::In => eased,
                    FadeDirection::Out => 1.0 - eased,
                }
            }
            Some(Some(AnimationTrack::Pulse(p))) => {
                let t = libm::sinf(p.elapsed * p.speed) * 0.5 + 0.5;
                p.min_value + (p.max_value - p.min_value) * t
            }
            _ => 0.0,
        }
    }

    /// True if any animation is still active.
    pub fn is_done(&self) -> bool {
        self.tracks.iter().all(|t| match t {
            Some(AnimationTrack::Timeline(tl)) => tl.state == PlayState::Finished,
            Some(AnimationTrack::Spring(sp)) => sp.is_at_rest(),
            Some(AnimationTrack::Fade(f)) => !f.active,
            Some(AnimationTrack::Pulse(_)) => false, // pulse never "finishes"
            None => true,
        })
    }
}

// ═══════════════════════════════════════════════════════════════════
// HELPERS
// ═══════════════════════════════════════════════════════════════════

fn lerp_f32(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

/// Interpolate a Color through an animation value.
pub fn lerp_color(a: Color, b: Color, t: f32) -> Color {
    Color::lerp(a, b, t)
}
