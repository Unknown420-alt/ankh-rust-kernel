//! Color type and blending operations

/// RGBA color value, stored as a single u32 for fast blending.
/// Layout: [R][G][B][A] in memory (little-endian u32: 0xAABBGGRR).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(C)]
pub struct Color {
    pub r: u8,
    pub g: u8,
    pub b: u8,
    pub a: u8,
}

impl Color {
    pub const fn new(r: u8, g: u8, b: u8, a: u8) -> Self {
        Color { r, g, b, a }
    }

    pub const fn rgb(r: u8, g: u8, b: u8) -> Self {
        Color { r, g, b, a: 255 }
    }

    pub fn from_u32(v: u32) -> Self {
        Color {
            r: (v & 0xFF) as u8,
            g: ((v >> 8) & 0xFF) as u8,
            b: ((v >> 16) & 0xFF) as u8,
            a: ((v >> 24) & 0xFF) as u8,
        }
    }

    /// Pack into BGRA u32 (native VGA/framebuffer format)
    pub fn to_bgra(self) -> u32 {
        (self.a as u32) << 24 | (self.b as u32) << 16 | (self.g as u32) << 8 | (self.r as u32)
    }

    /// Pack into RGBA u32
    pub fn to_rgba(self) -> u32 {
        (self.a as u32) << 24 | (self.r as u32) << 16 | (self.g as u32) << 8 | (self.b as u32)
    }

    /// Alpha-blend `src` over `dst` (premultiplied alpha)
    pub fn blend(dst: Color, src: Color) -> Color {
        let a = src.a as u32;
        let inv = 255 - a;
        Color {
            r: ((dst.r as u32 * inv + src.r as u32 * a) / 255) as u8,
            g: ((dst.g as u32 * inv + src.g as u32 * a) / 255) as u8,
            b: ((dst.b as u32 * inv + src.b as u32 * a) / 255) as u8,
            a: 255,
        }
    }

    /// Linearly interpolate between two colors by factor t in [0.0, 1.0]
    pub fn lerp(a: Color, b: Color, t: f32) -> Color {
        let t = t.clamp(0.0, 1.0);
        let it = 1.0 - t;
        Color {
            r: (a.r as f32 * it + b.r as f32 * t) as u8,
            g: (a.g as f32 * it + b.g as f32 * t) as u8,
            b: (a.b as f32 * it + b.b as f32 * t) as u8,
            a: (a.a as f32 * it + b.a as f32 * t) as u8,
        }
    }

    // ── Named constants ──────────────────────────────────────────────
    pub const TRANSPARENT: Self = Self { r: 0, g: 0, b: 0, a: 0 };
    pub const BLACK: Self = Self::rgb(0, 0, 0);
    pub const WHITE: Self = Self::rgb(255, 255, 255);
    pub const RED: Self = Self::rgb(255, 0, 0);
    pub const GREEN: Self = Self::rgb(0, 200, 0);
    pub const BLUE: Self = Self::rgb(0, 100, 255);
    pub const DARK_GRAY: Self = Self::rgb(40, 40, 40);
    pub const LIGHT_GRAY: Self = Self::rgb(200, 200, 200);
    pub const ANKH_BLUE: Self = Self::rgb(30, 120, 220);
    pub const ANKH_DARK: Self = Self::rgb(24, 24, 32);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn blend_works() {
        let bg = Color::BLACK;
        let fg = Color::new(255, 255, 255, 128);
        let result = Color::blend(bg, fg);
        assert!(result.r > 0 && result.r < 255);
    }
}
