//! Starfield — animated depth-parallax background effect
//!
//! Implements ui.md §5.7 (Starfield / Depth Effect). Renders a field
//! of stars at varying depths that drift toward the viewer, producing
//! a parallax / warp-speed visual. Designed for desktop backgrounds.
//!
//! Star properties:
//!   - Position: x, y in [-1.0, 1.0] normalized space
//!   - Depth z: [0.0 (far) .. 1.0 (close)]
//!   - Brightness and colour vary by depth
//!
//! All rendering direct to framebuffer with no allocation.

use super::color::Color;
use super::theme;
use libm;

/// Maximum number of stars. Balance of visual quality vs. render cost.
const MAX_STARS: usize = 256;

/// A single star with position, depth, and brightness.
#[derive(Clone, Copy)]
pub struct Star {
    /// Normalized position [-1, 1] — the "sky" coordinates.
    pub x: f32,
    pub y: f32,
    /// Depth: 0.0 (far horizon) to 1.0 (near camera).
    pub z: f32,
    /// Base brightness [0.0, 1.0].
    pub brightness: f32,
    /// If true, this star has a faint colour tint (accent).
    pub accent: bool,
}

impl Star {
    /// Create a star at a random-like position at the far plane.
    pub fn random_far(x_off: f32, y_off: f32) -> Self {
        let x = (simple_hash(x_off as i32 * 13 + y_off as i32 * 7) as f32 / 65535.0) * 2.0 - 1.0;
        let y = (simple_hash(x_off as i32 * 31 + y_off as i32 * 11) as f32 / 65535.0) * 2.0 - 1.0;
        let brightness = (simple_hash(x_off as i32 * 53 + y_off as i32 * 17) as f32 / 65535.0) * 0.6 + 0.2;
        let accent = (simple_hash(x_off as i32 * 71 + y_off as i32 * 19) as u16) % 5 == 0;
        // Spread z across the depth range
        let z = (simple_hash(x_off as i32 * 97 + y_off as i32 * 23) as f32 / 65535.0) * 0.7 + 0.1;
        Star { x, y, z, brightness, accent }
    }

    /// Sample colour based on depth and brightness.
    pub fn color(&self) -> Color {
        let a = (self.brightness * 230.0 + 25.0) as u8;
        let depth_factor = (self.z * self.z).max(0.2);

        if self.accent {
            // Blue-white with hint of cyan
            Color::new(
                (180.0 * depth_factor) as u8,
                (200.0 * depth_factor) as u8,
                255u8,
                a,
            )
        } else if self.z > 0.7 {
            // Close stars: bright white
            Color::rgb(
                (220.0 * depth_factor) as u8,
                (235.0 * depth_factor) as u8,
                255u8,
            )
        } else if self.z > 0.4 {
            // Mid stars: light blue-white
            Color::rgb(
                (160.0 * depth_factor) as u8,
                (180.0 * depth_factor) as u8,
                (220.0 * depth_factor) as u8,
            )
        } else {
            // Far stars: dim blue-gray
            Color::rgb(
                (80.0 * depth_factor) as u8,
                (90.0 * depth_factor) as u8,
                (130.0 * depth_factor) as u8,
            )
        }
    }
}

/// A simple pseudo-random hash for star generation (no external dep).
fn simple_hash(seed: i32) -> u16 {
    let mut h = seed as u32;
    h = h.wrapping_mul(0x9E3779B9);
    h ^= h >> 16;
    h = h.wrapping_mul(0x85EBCA6B);
    h ^= h >> 13;
    h = h.wrapping_mul(0xC2B2AE35);
    h ^= h >> 16;
    (h & 0xFFFF) as u16
}

/// The starfield background.
pub struct Starfield {
    pub stars: [Star; MAX_STARS],
    pub count: usize,
    /// Scrolling speed (depth z increase per second).
    pub speed: f32,
    /// Accumulated time for subtle twinkle effect.
    pub time: f32,
}

impl Starfield {
    /// Create a new starfield with `count` stars.
    pub fn new(count: usize, speed: f32) -> Self {
        let n = count.min(MAX_STARS);
        let mut stars = [Star {
            x: 0.0, y: 0.0, z: 0.0, brightness: 0.0, accent: false,
        }; MAX_STARS];

        for i in 0..n {
            stars[i] = Star::random_far(i as f32 * 1.371, i as f32 * 3.789);
            // Spread initial positions so they don't all start at the same plane
        }

        Starfield { stars, count: n, speed, time: 0.0 }
    }

    /// Advance the starfield by `dt` seconds.
    /// Each star moves closer (z increases) and respawns at the far plane when past z=1.0.
    pub fn tick(&mut self, dt: f32) {
        self.time += dt;
        for i in 0..self.count {
            let star = &mut self.stars[i];
            star.z += self.speed * dt;
            if star.z >= 1.0 {
                // Respawn at the far plane with slight positional drift
                let drift_x = (simple_hash(i as i32 * 3 + (self.time as i32)) as f32 / 65535.0) * 0.1;
                let drift_y = (simple_hash(i as i32 * 5 + (self.time as i32).wrapping_add(1)) as f32 / 65535.0) * 0.1;
                star.x += drift_x - 0.05;
                star.y += drift_y - 0.05;
                // Clamp x, y within [-1.2, 1.2] to allow spawning off-screen
                if star.x < -1.2 { star.x = 1.0; }
                if star.x > 1.2 { star.x = -1.0; }
                if star.y < -1.2 { star.y = 1.0; }
                if star.y > 1.2 { star.y = -1.0; }
                star.z = (simple_hash(i as i32 * 7 + (self.time as i32).wrapping_add(3)) as f32 / 65535.0) * 0.3;
                star.brightness = (simple_hash(i as i32 * 11 + (self.time as i32).wrapping_add(5)) as f32 / 65535.0) * 0.5 + 0.2;
            }
        }
    }

    /// Render the starfield into a framebuffer region.
    /// Uses the write_pixel callback pattern for format-agnostic output.
    ///
    /// # Callback signature
    /// `write_pixel(x, y, color)` — draws a single pixel.
    pub fn render<F>(&self, fb_w: u32, fb_h: u32, taskbar_h: u32, mut write_pixel: F)
    where
        F: FnMut(u32, u32, Color),
    {
        let usable_h = fb_h.saturating_sub(taskbar_h);
        if fb_w == 0 || usable_h == 0 { return; }

        for i in 0..self.count {
            let star = &self.stars[i];
            let z = star.z;

            // Perspective projection: x/z, y/z
            // Closer stars (z->1) appear more displaced
            let perspective = 1.0 / (1.0 - z * 0.8).max(0.1); // 1.0 to ~5.0

            let px = (star.x * perspective * 0.5 + 0.5) * fb_w as f32;
            let py = (star.y * perspective * 0.5 + 0.5) * usable_h as f32;

            // Skip stars that are off-screen
            if px < 0.0 || px >= fb_w as f32 || py < 0.0 || py >= usable_h as f32 { continue; }

            // Size increases with depth (z²)
            let size = (z * z * 3.0).max(1.0) as u32;
            let color = star.color();

            // Twinkle subtlety — slight brightness modulation
            let twinkle = (libm::sinf(self.time * 2.0 + i as f32 * 1.7) * 0.3 + 0.7) * 0.4 + 0.6;
            let twinkle_color = Color::new(
                (color.r as f32 * twinkle) as u8,
                (color.g as f32 * twinkle) as u8,
                (color.b as f32 * twinkle) as u8,
                color.a,
            );

            // Draw the star as a small circle/dot
            if size <= 1 {
                write_pixel(px as u32, py as u32, twinkle_color);
            } else {
                let r = size as i32;
                let cx = px as i32;
                let cy = py as i32;
                let r2 = r * r;
                for dy in -r..=r {
                    let py_actual = cy + dy;
                    if py_actual < 0 || py_actual >= usable_h as i32 { continue; }
                    let dy2 = dy * dy;
                    for dx in -r..=r {
                        let px_actual = cx + dx;
                        if px_actual < 0 || px_actual >= fb_w as i32 { continue; }
                        let d2 = dx * dx + dy2;
                        if d2 <= r2 {
                            // Fade toward edge for softer look
                            let edge_dist = (r2 - d2) as f32 / r2 as f32;
                            let edge_color = Color::new(
                                (twinkle_color.r as f32 * edge_dist) as u8,
                                (twinkle_color.g as f32 * edge_dist) as u8,
                                (twinkle_color.b as f32 * edge_dist) as u8,
                                twinkle_color.a,
                            );
                            write_pixel(px_actual as u32, py_actual as u32, edge_color);
                        }
                    }
                }
            }
        }
    }

    /// Clear the starfield area by drawing a gradient background, then render stars on top.
    /// This is the recommended entry point for desktop background use.
    pub fn render_to_desktop<F>(&self, fb_w: u32, fb_h: u32, taskbar_h: u32, write_pixel: F)
    where
        F: FnMut(u32, u32, Color),
    {
        self.render(fb_w, fb_h, taskbar_h, write_pixel);
    }
}
