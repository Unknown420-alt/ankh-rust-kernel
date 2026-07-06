# ANKH OS — Complete Graphical Stack Technical Design Document

**Classification:** Internal Architecture Reference
**Version:** 1.0
**Status:** Design Phase

---

# Table of Contents

1. [Foundation: UEFI & Framebuffer](#1-foundation)
2. [Rendering Engine](#2-rendering-engine)
3. [Double Buffering & Display Sync](#3-double-buffering)
4. [Text Rendering](#4-text-rendering)
5. [Animation Engine](#5-animation-engine)
6. [Widget Framework](#6-widget-framework)
7. [Window Manager & Compositor](#7-window-manager)
8. [Event System](#8-event-system)
9. [Shell Design](#9-shell)
10. [GPU Acceleration Roadmap](#10-gpu-acceleration)
11. [Memory Architecture](#11-memory-architecture)
12. [Performance Engineering](#12-performance)
13. [Complete Module Architecture](#13-architecture)
14. [Existing Project Analysis](#14-prior-art)
15. [Crate Structure](#15-crate-structure)
16. [Development Roadmap](#16-roadmap)
17. [Risks & Scalability](#17-risks)

---

# 1. Foundation: UEFI & Framebuffer

## 1.1 UEFI Graphics Output Protocol (GOP)

GOP is the UEFI-native mechanism for obtaining a linear framebuffer before handing off to the kernel. It replaces the legacy VGA/VESA BIOS Extensions (VBE) entirely and is the only correct path for a modern bare-metal OS.

### Protocol Discovery

The UEFI firmware exposes GOP through its handle database. During boot services, before `ExitBootServices()` is called, you locate the protocol using its GUID and query the available video modes:

```rust
// boot-stage only — runs before ExitBootServices
pub const EFI_GRAPHICS_OUTPUT_PROTOCOL_GUID: Guid = Guid::from_fields(
    0x9042a9de, 0x23dc, 0x4a38,
    &[0x96, 0xfb, 0x7a, 0xde, 0xd0, 0x80, 0x51, 0x6a],
);

#[repr(C)]
pub struct GopMode {
    pub max_mode:          u32,
    pub mode:              u32,
    pub info:              *const GopModeInfo,
    pub size_of_info:      usize,
    pub frame_buffer_base: u64,     // ← physical address of linear framebuffer
    pub frame_buffer_size: usize,
}

#[repr(C)]
pub struct GopModeInfo {
    pub version:               u32,
    pub horizontal_resolution: u32,
    pub vertical_resolution:   u32,
    pub pixel_format:          PixelFormat,
    pub pixel_bitmask:         PixelBitmask,
    pub pixels_per_scan_line:  u32,    // ← may differ from horizontal_resolution
}

#[repr(u32)]
pub enum PixelFormat {
    RedGreenBlueReserved8BitPerColor = 0,  // RGB-X  (most common on modern hardware)
    BlueGreenRedReserved8BitPerColor = 1,  // BGR-X  (common on older/embedded)
    BitMask                          = 2,  // custom layout, read PixelBitmask
    BltOnly                          = 3,  // no direct framebuffer access
}
```

### Mode Selection Strategy

```rust
pub struct DisplayMode {
    pub width:              u32,
    pub height:             u32,
    pub pixels_per_scanline: u32,
    pub pixel_format:       PixelFormat,
    pub framebuffer_base:   *mut u8,
    pub framebuffer_size:   usize,
    pub stride_bytes:       usize,    // pixels_per_scanline * bytes_per_pixel
}

pub fn select_best_mode(gop: *mut GopProtocol) -> DisplayMode {
    // Priority: largest resolution that fits within 4K,
    // preferring native panel resolution.
    // Fall back to 1920×1080 if native exceeds render budget.
    let mut best_mode = 0u32;
    let mut best_pixels = 0u64;

    for mode_idx in 0..max_modes {
        let info = query_mode(gop, mode_idx);
        let pixels = info.horizontal_resolution as u64 * info.vertical_resolution as u64;
        if pixels > best_pixels && info.pixel_format != PixelFormat::BltOnly {
            best_pixels = pixels;
            best_mode = mode_idx;
        }
    }
    set_mode(gop, best_mode);
    extract_framebuffer_info(gop)
}
```

### Critical: `pixels_per_scan_line` vs Width

This distinction trips up most first-time framebuffer implementors. Hardware may pad each scanline to a power-of-two boundary for alignment:

```
Width = 1920 pixels
pixels_per_scan_line = 2048 pixels  ← actual stride

Row N starts at: framebuffer_base + N * pixels_per_scan_line * bytes_per_pixel
                                         ↑ NOT horizontal_resolution
```

**Never use `horizontal_resolution` as your stride.** Always use `pixels_per_scan_line`.

## 1.2 Framebuffer Memory Layout

```
Physical Memory:
┌─────────────────────────────────────────────────────────┐
│ framebuffer_base (e.g., 0xFD000000)                     │
│                                                         │
│  Row 0:  [P00][P01][P02]...[P1919][PAD...PAD]  ← 2048px │
│  Row 1:  [P00][P01][P02]...[P1919][PAD...PAD]           │
│  ...                                                    │
│  Row 1079: [P00]...[P1919][PAD...PAD]                   │
│                                                         │
│  Total size = pixels_per_scan_line * height * bpp       │
└─────────────────────────────────────────────────────────┘

Each pixel (RGB-X / BGR-X):
┌────┬────┬────┬────┐
│ B  │ G  │ R  │ X  │   BGR-X (0xBBGGRRxx in little-endian u32)
└────┴────┴────┴────┘
  +0   +1   +2   +3

┌────┬────┬────┬────┐
│ R  │ G  │ B  │ X  │   RGB-X (0xRRGGBBxx)
└────┴────┴────┴────┘
```

### Pixel Write Abstraction

```rust
pub struct Framebuffer {
    base:    *mut u32,
    width:   u32,
    height:  u32,
    stride:  u32,      // pixels_per_scan_line
    format:  PixelFormat,
}

impl Framebuffer {
    #[inline(always)]
    pub fn write_pixel(&mut self, x: u32, y: u32, color: Color) {
        debug_assert!(x < self.width && y < self.height);
        let offset = y * self.stride + x;
        let raw = match self.format {
            PixelFormat::RedGreenBlueReserved8BitPerColor =>
                ((color.r as u32) << 16) | ((color.g as u32) << 8) | (color.b as u32),
            PixelFormat::BlueGreenRedReserved8BitPerColor =>
                ((color.b as u32) << 16) | ((color.g as u32) << 8) | (color.r as u32),
            _ => self.convert_bitmask(color),
        };
        unsafe { self.base.add(offset as usize).write_volatile(raw) };
    }

    #[inline(always)]
    pub fn pixel_ptr(&mut self, x: u32, y: u32) -> *mut u32 {
        unsafe { self.base.add((y * self.stride + x) as usize) }
    }
}
```

## 1.3 UEFI to Kernel Framebuffer Handoff

Before `ExitBootServices()`, capture everything you need from the GOP structure. After `ExitBootServices()` the firmware is gone — pointers into UEFI structures are invalid:

```rust
// Captured during UEFI boot, stored in a static known to the kernel
#[repr(C)]
pub struct BootFramebufferInfo {
    pub base:    u64,     // physical address — must be mapped by kernel page tables
    pub size:    u64,
    pub width:   u32,
    pub height:  u32,
    pub stride:  u32,
    pub format:  u32,     // 0=RGB, 1=BGR, 2=bitmask
    pub r_mask:  u32,     // only valid if format==2
    pub g_mask:  u32,
    pub b_mask:  u32,
}

// Passed to kernel via boot info struct (e.g. Limine/custom boot protocol)
// Kernel maps [base, base+size) as WC (write-combining) for performance
```

### Write-Combining Memory Type

Mapping the framebuffer as Write-Back cached causes cache pollution. Map it as **Write-Combining (WC)** using PAT (Page Attribute Table):

```
PAT entry 1 = WC  (PAT bit set in PTE)
Page table entry for framebuffer pages:
  PWT=0, PCD=1, PAT=1  → selects PAT entry 3 → Write-Combining
```

WC coalesces writes into cache lines before flushing to the display controller, giving 2–8× throughput improvement over uncached writes.

## 1.4 Multiple Monitors

UEFI exposes one GOP per connected display (or one GOP for all, depending on firmware). Each GOP has its own framebuffer base address. After boot:

```rust
pub struct DisplayManager {
    displays: ArrayVec<Display, 8>,   // no_std: fixed-capacity array
    primary:  usize,
}

pub struct Display {
    pub fb:        Framebuffer,
    pub id:        u32,
    pub rect:      Rect,        // position in virtual desktop space
    pub scale:     f32,         // HiDPI scale factor (1.0, 1.5, 2.0)
    pub refresh_hz: u32,
}

impl DisplayManager {
    pub fn virtual_desktop_rect(&self) -> Rect {
        // union of all display rects
        self.displays.iter().fold(Rect::ZERO, |acc, d| acc.union(d.rect))
    }

    pub fn display_for_point(&self, p: Point) -> Option<&Display> {
        self.displays.iter().find(|d| d.rect.contains(p))
    }
}
```

---

# 2. Rendering Engine

## 2.1 Architecture Overview

```
Application / Widget System
         │
         ▼
  ┌─────────────┐
  │  Draw Call  │  ← high-level: DrawRect, DrawText, DrawImage
  │   Encoder   │
  └──────┬──────┘
         │  Command List
         ▼
  ┌─────────────┐
  │   Render    │  ← sorts, batches, culls
  │    Graph    │
  └──────┬──────┘
         │  Render Passes
         ▼
  ┌─────────────┐
  │  Software   │  ← executes rasterization
  │  Rasterizer │
  └──────┬──────┘
         │  Pixels
         ▼
  ┌─────────────┐
  │   Back      │  ← accumulates frame
  │   Buffer    │
  └──────┬──────┘
         │  Present (dirty rect blit)
         ▼
  ┌─────────────┐
  │  Front      │  ← visible framebuffer
  │  Buffer     │
  └─────────────┘
```

## 2.2 Draw Command Encoding

Commands are encoded into a flat arena-allocated buffer. This is cache-friendly and avoids dynamic dispatch:

```rust
#[repr(u8)]
pub enum DrawCmd {
    Clear        { color: Color },
    FillRect     { rect: Rect, color: Color },
    FillRRect    { rect: Rect, radius: f32, color: Color },
    StrokeRect   { rect: Rect, width: f32, color: Color },
    FillCircle   { center: Point, radius: f32, color: Color },
    DrawLine     { a: Point, b: Point, width: f32, color: Color },
    FillGradient { rect: Rect, grad: GradientId },
    DrawGlyph    { pos: Point, glyph: GlyphId, color: Color },
    DrawSprite   { dst: Rect, sprite: SpriteId, src: Rect },
    PushClip     { rect: Rect },
    PopClip,
    PushAlpha    { alpha: u8 },
    PopAlpha,
    Shadow       { rect: Rect, blur: f32, color: Color, spread: f32 },
    Blur         { rect: Rect, radius: f32 },
}

pub struct CommandBuffer {
    cmds:  ArenaVec<DrawCmd>,   // arena-allocated, reset each frame
    clips: ArrayVec<Rect, 64>, // clip stack
}

impl CommandBuffer {
    pub fn fill_rrect(&mut self, rect: Rect, radius: f32, color: Color) {
        self.cmds.push(DrawCmd::FillRRect { rect, radius, color });
    }
    pub fn push_clip(&mut self, rect: Rect) {
        let clipped = match self.clips.last() {
            Some(&parent) => parent.intersect(rect),
            None => rect,
        };
        self.clips.push(clipped);
        self.cmds.push(DrawCmd::PushClip { rect: clipped });
    }
}
```

## 2.3 Render Graph

The render graph describes dependency relationships between render passes. Each pass reads from some set of textures and writes to an output:

```rust
pub struct RenderGraph {
    passes: ArrayVec<RenderPass, 32>,
    edges:  ArrayVec<(PassId, PassId), 128>,
}

pub struct RenderPass {
    pub id:      PassId,
    pub name:    &'static str,
    pub inputs:  ArrayVec<ResourceId, 8>,
    pub output:  ResourceId,
    pub cmds:    CommandBuffer,
    pub dirty:   DirtyRegion,
}

// Example graph for a single frame:
//
// [Background]──────────────┐
// [Windows Layer]───────────┤
// [Shadow Pass]─────────────┤→ [Compositor] → [Post-Process] → [Present]
// [UI Overlay]──────────────┤
// [Cursor Pass]─────────────┘
```

## 2.4 Software Rasterizer

### Coordinate System

```
Screen space:                  Subpixel (26.6 fixed point):
(0,0)────────► X              Stored as i32: value * 64
│                             e.g., 3.5px = 224
│                             Sub-pixel precision for AA
▼
Y
```

### Alpha Blending

All compositing uses premultiplied alpha, which handles the gamma/blending boundary correctly and is cheaper to compute:

```rust
// Premultiplied alpha blend: dst = src_premul + dst * (1 - src.a)
#[inline(always)]
pub fn blend_premul(dst: u32, src: u32) -> u32 {
    let sa = (src >> 24) as u32;
    let inv_sa = 255 - sa;

    // Unpack
    let sr = (src >> 16) & 0xFF;
    let sg = (src >>  8) & 0xFF;
    let sb =  src        & 0xFF;
    let dr = (dst >> 16) & 0xFF;
    let dg = (dst >>  8) & 0xFF;
    let db =  dst        & 0xFF;
    let da = (dst >> 24) & 0xFF;

    // Blend: out = src + dst * (1 - alpha) / 255
    let out_r = sr + ((dr * inv_sa + 127) / 255);
    let out_g = sg + ((dg * inv_sa + 127) / 255);
    let out_b = sb + ((db * inv_sa + 127) / 255);
    let out_a = sa + ((da * inv_sa + 127) / 255);

    (out_a << 24) | (out_r << 16) | (out_g << 8) | out_b
}

// SIMD-accelerated version (SSE2) for scanline fills:
#[cfg(target_feature = "sse2")]
pub unsafe fn blend_scanline_sse2(
    dst: *mut u32,
    src: *const u32,
    count: usize,
    alpha: u8,
) {
    // Process 4 pixels per iteration using __m128i
    // Pack alpha into all lanes, multiply, shift, add
    // See implementation §12 SIMD section
}
```

### Rounded Rectangle Rasterization

Rounded rectangles are the most common primitive in modern UIs. An efficient implementation avoids per-pixel sqrt:

```rust
pub fn fill_rrect(
    buf: &mut BackBuffer,
    rect: Rect,
    radius: f32,
    color: Color,
    clip: Rect,
) {
    let r = radius.min(rect.width() as f32 / 2.0).min(rect.height() as f32 / 2.0);
    let r2 = r * r;

    let x0 = rect.x.max(clip.x);
    let y0 = rect.y.max(clip.y);
    let x1 = (rect.x + rect.w).min(clip.x + clip.w);
    let y1 = (rect.y + rect.h).min(clip.y + clip.h);

    for py in y0..y1 {
        // Determine scanline x-span, accounting for corner circles
        let (scan_x0, scan_x1) = scanline_rrect_span(py, rect, r, r2);
        let sx0 = scan_x0.max(x0);
        let sx1 = scan_x1.min(x1);
        if sx0 >= sx1 { continue; }

        // AA at left/right edges (1px coverage)
        buf.fill_span_aa(py, sx0, sx1, color);
    }
}

fn scanline_rrect_span(y: i32, rect: Rect, r: f32, r2: f32) -> (i32, i32) {
    let fy = y as f32 + 0.5;

    // Corner circles
    let corner_y_top    = rect.y as f32 + r;
    let corner_y_bottom = (rect.y + rect.h) as f32 - r;

    if fy < corner_y_top {
        let dy = corner_y_top - fy;
        let dx = (r2 - dy * dy).max(0.0).sqrt();
        ((rect.x as f32 + r - dx) as i32,
         (rect.x as f32 + rect.w as f32 - r + dx) as i32)
    } else if fy > corner_y_bottom {
        let dy = fy - corner_y_bottom;
        let dx = (r2 - dy * dy).max(0.0).sqrt();
        ((rect.x as f32 + r - dx) as i32,
         (rect.x as f32 + rect.w as f32 - r + dx) as i32)
    } else {
        (rect.x, rect.x + rect.w)
    }
}
```

### Box Shadow

Approximate Gaussian blur with three passes of box blur. Three passes converge to Gaussian:

```rust
pub fn draw_shadow(
    buf: &mut BackBuffer,
    rect: Rect,
    blur_radius: f32,
    spread: f32,
    color: Color,
) {
    // 1. Expand rect by spread
    let expanded = rect.expand(spread as i32);

    // 2. Render shadow rect into temporary alpha buffer
    let mut shadow_buf = AlphaBuffer::new(expanded.w as usize, expanded.h as usize);
    shadow_buf.fill_rrect_alpha(expanded, color.a);

    // 3. Three passes of horizontal + vertical box blur
    let k = blur_radius as usize;
    box_blur_h(&mut shadow_buf, k);
    box_blur_v(&mut shadow_buf, k);
    box_blur_h(&mut shadow_buf, k);
    box_blur_v(&mut shadow_buf, k);
    box_blur_h(&mut shadow_buf, k);
    box_blur_v(&mut shadow_buf, k);

    // 4. Composite onto back buffer with shadow color
    buf.composite_alpha(&shadow_buf, expanded.origin(), color);
}
```

### Anti-Aliasing

For text and vector paths: **coverage-based AA** via sub-pixel sampling. For geometric primitives: **analytical AA** at edge pixels.

```rust
// Analytical AA for axis-aligned edges — correct coverage without sampling
fn aa_edge_coverage(pixel_center: f32, edge: f32) -> f32 {
    // Returns 0.0..=1.0 coverage for a pixel at center given an edge
    (0.5 + (edge - pixel_center)).clamp(0.0, 1.0)
}
```

For diagonal lines and curves: use a 4×4 SSAA grid with 16-sample coverage:

```rust
const SSAA_OFFSETS_4X4: [(f32, f32); 16] = [
    (0.125, 0.125), (0.375, 0.125), (0.625, 0.125), (0.875, 0.125),
    (0.125, 0.375), (0.375, 0.375), (0.625, 0.375), (0.875, 0.375),
    // ...
];

fn ssaa_coverage(shape: &impl Shape, px: i32, py: i32) -> f32 {
    let hits = SSAA_OFFSETS_4X4.iter()
        .filter(|(ox, oy)| shape.contains(px as f32 + ox, py as f32 + oy))
        .count();
    hits as f32 / 16.0
}
```

## 2.5 Gradient Rendering

```rust
pub enum Gradient {
    Linear {
        p0: Point, p1: Point,
        stops: ArrayVec<ColorStop, 8>,
    },
    Radial {
        center: Point,
        radius: f32,
        stops: ArrayVec<ColorStop, 8>,
    },
    Conic {
        center: Point,
        angle: f32,
        stops: ArrayVec<ColorStop, 8>,
    },
}

pub struct ColorStop {
    pub position: f32,   // 0.0..=1.0
    pub color:    Color,
}

fn sample_gradient(grad: &Gradient, p: Point) -> Color {
    let t = match grad {
        Gradient::Linear { p0, p1, .. } => {
            let d = *p1 - *p0;
            let len2 = d.x * d.x + d.y * d.y;
            let pp = p - *p0;
            ((pp.x * d.x + pp.y * d.y) / len2).clamp(0.0, 1.0)
        }
        Gradient::Radial { center, radius, .. } => {
            let dx = p.x - center.x;
            let dy = p.y - center.y;
            ((dx * dx + dy * dy).sqrt() / radius).clamp(0.0, 1.0)
        }
        Gradient::Conic { center, angle, .. } => {
            let dx = p.x - center.x;
            let dy = p.y - center.y;
            let a = dy.atan2(dx) - angle;
            (a / (2.0 * core::f32::consts::PI)).rem_euclid(1.0)
        }
    };
    interpolate_stops(grad.stops(), t)
}
```

## 2.6 Dirty Rectangle Rendering

Redrawing the entire framebuffer every frame at 1080p costs ~8MB of writes per frame. Dirty rect tracking reduces this to only changed regions:

```rust
pub struct DirtyRegion {
    rects: ArrayVec<Rect, 32>,
    merged: Rect,
    full_dirty: bool,
}

impl DirtyRegion {
    pub fn mark(&mut self, rect: Rect) {
        if self.full_dirty { return; }
        if self.rects.len() >= 32 {
            // Overflow: merge everything into one big dirty rect
            self.merged = self.rects.iter().fold(Rect::ZERO, |a, r| a.union(*r));
            self.full_dirty = true;
            return;
        }
        // Try to merge with existing rect if overlap is large enough
        for existing in &mut self.rects {
            if existing.intersects(rect) {
                *existing = existing.union(rect);
                return;
            }
        }
        self.rects.push(rect);
    }

    pub fn iter_rects(&self) -> impl Iterator<Item = &Rect> {
        if self.full_dirty {
            core::slice::from_ref(&self.merged).iter()
        } else {
            self.rects.iter()
        }
    }
}
```

---

# 3. Double Buffering & Display Sync

## 3.1 Buffer Architecture

```
Memory Layout:

 Kernel Heap:
 ┌─────────────────────────────┐
 │   Back Buffer A             │  ← renderer writes here
 │   (1920×1080×4 = 8.3MB)     │
 ├─────────────────────────────┤
 │   Back Buffer B             │  ← triple buffer spare
 │   (8.3MB)                   │
 └─────────────────────────────┘

 UEFI Framebuffer (WC mapped):
 ┌─────────────────────────────┐
 │   Front Buffer              │  ← display controller reads this
 │   (hardware controlled)     │
 └─────────────────────────────┘
```

## 3.2 Page Flipping vs. Blit

**Page flipping** (pointing the display controller at a different physical address) requires hardware support — possible with some framebuffers, but GOP doesn't guarantee you can change `FrameBufferBase` at runtime. **Blit** is always safe:

```rust
pub struct DisplaySync {
    back_a:   Box<[u32]>,    // 1920*2048 = 3,932,160 u32s = ~15MB for stride-padded
    back_b:   Box<[u32]>,    // triple buffer
    front:    Framebuffer,   // points to UEFI framebuffer
    current:  usize,         // 0 = back_a is active, 1 = back_b
    dirty:    DirtyRegion,
}

impl DisplaySync {
    pub fn present(&mut self) {
        let back = if self.current == 0 { &self.back_a } else { &self.back_b };

        for dirty_rect in self.dirty.iter_rects() {
            self.blit_rect(back, *dirty_rect);
        }
        self.dirty.clear();

        // Swap: next frame writes to the other back buffer
        self.current ^= 1;
    }

    fn blit_rect(&mut self, src: &[u32], rect: Rect) {
        for y in rect.y..rect.y + rect.h {
            let src_off = (y * self.front.stride + rect.x) as usize;
            let dst_ptr = self.front.pixel_ptr(rect.x as u32, y as u32);
            unsafe {
                core::ptr::copy_nonoverlapping(
                    src.as_ptr().add(src_off),
                    dst_ptr,
                    rect.w as usize,
                );
            }
        }
    }
}
```

## 3.3 VSync Without an OS

Without OS-level vsync support, the options on bare metal are:

1. **Timer-based pacing:** Set a 16.67ms timer (60Hz) and only present at timer ticks. The kernel already has a 100Hz PIT/HPET timer — configure an additional timer at 60Hz for display.

2. **Spin-wait on vblank:** Some display controllers expose a vblank register. VirtIO GPU (your QEMU target) exposes this via the `VIRTIO_GPU_CMD_GET_DISPLAY_INFO` and fence mechanisms.

3. **Frame pacing with timestamp:** Track the last present timestamp using `RDTSC` and delay the next present to maintain frame budget:

```rust
pub struct FramePacer {
    last_present_tsc: u64,
    target_interval:  u64,   // TSC ticks per frame (e.g., 16.67ms worth)
}

impl FramePacer {
    pub fn wait_for_frame_budget(&mut self) {
        loop {
            let now = unsafe { core::arch::x86_64::_rdtsc() };
            let elapsed = now.wrapping_sub(self.last_present_tsc);
            if elapsed >= self.target_interval { break; }
            // Spin or yield to scheduler
            core::hint::spin_loop();
        }
        self.last_present_tsc = unsafe { core::arch::x86_64::_rdtsc() };
    }
}
```

---

# 4. Text Rendering

## 4.1 Bitmap Fonts (MVP)

Bitmap fonts are mandatory for MVP. They require zero external dependencies and are trivially `no_std`:

```rust
// Embed font at compile time: PSF2 format (used by Linux console)
static FONT_DATA: &[u8] = include_bytes!("../assets/fonts/terminus-16.psf2");

#[repr(C)]
struct Psf2Header {
    magic:       u32,   // 0x864ab572
    version:     u32,
    header_size: u32,
    flags:       u32,
    num_glyphs:  u32,
    bytes_per_glyph: u32,
    height:      u32,
    width:       u32,
}

pub struct BitmapFont {
    header:  &'static Psf2Header,
    glyphs:  &'static [u8],
}

impl BitmapFont {
    pub fn draw_char(&self, buf: &mut BackBuffer, c: char, x: i32, y: i32, color: Color) {
        let glyph_idx = self.unicode_map(c).unwrap_or(0);
        let bpg = self.header.bytes_per_glyph as usize;
        let glyph = &self.glyphs[glyph_idx * bpg..(glyph_idx + 1) * bpg];

        let w = self.header.width as i32;
        let h = self.header.height as i32;
        let bytes_per_row = (w + 7) / 8;

        for row in 0..h {
            for col in 0..w {
                let byte = glyph[(row * bytes_per_row + col / 8) as usize];
                let bit = 7 - (col % 8);
                if byte & (1 << bit) != 0 {
                    buf.write_pixel(x + col, y + row, color);
                }
            }
        }
    }
}
```

## 4.2 TrueType / OpenType Rasterization

For production-quality text, implement a TrueType rasterizer. The algorithm:

```
1. Parse TTF file (sfnt container, glyf table for outlines)
2. Load glyph: contours as quadratic Bézier splines (TTF) or cubic (OTF/CFF)
3. Scale to desired pixel size using FUnits → pixels transform
4. Rasterize: scan-line fill using winding number / even-odd rule
5. Anti-alias: 4× or 8× supersampling, or analytical coverage
6. Cache rendered glyph in GlyphAtlas
```

### Outline Rasterization

```rust
pub struct GlyphOutline {
    contours: ArrayVec<Contour, 16>,
}

pub struct Contour {
    points: ArrayVec<BezPoint, 128>,
    closed: bool,
}

pub struct BezPoint {
    x: f32, y: f32,
    on_curve: bool,   // false = quadratic control point
}

// Scan-line rasterization using coverage accumulation
pub fn rasterize_outline(
    outline: &GlyphOutline,
    width: u32,
    height: u32,
) -> GlyphBitmap {
    let mut coverage = vec![0f32; (width * height) as usize];

    for contour in &outline.contours {
        // Decompose into line segments (subdivide beziers)
        let segments = contour.decompose_to_lines(FLATNESS);
        for seg in &segments {
            // Compute coverage contribution to each scanline crossing
            accumulate_coverage(&mut coverage, width, seg);
        }
    }

    // Convert float coverage to u8 alpha
    GlyphBitmap {
        width, height,
        data: coverage.iter().map(|&c| (c.abs().min(1.0) * 255.0) as u8).collect(),
    }
}
```

### Font Atlas

All rendered glyphs are packed into a texture atlas to enable batch drawing:

```rust
pub struct GlyphAtlas {
    // Atlas texture: 2048×2048 RGBA8 = 16MB
    texture: Box<[u32; 2048 * 2048]>,
    packer:  RectPacker,                     // shelf packing algorithm
    cache:   HashMap<GlyphKey, AtlasEntry>,  // GlyphKey = (font_id, size, glyph_id)
}

#[derive(Clone, Copy)]
pub struct AtlasEntry {
    pub uv_rect:  Rect,    // in pixels within atlas
    pub offset:   Point,   // bearing offset
    pub advance:  f32,     // horizontal advance
}

pub struct GlyphKey {
    pub font_id:  u16,
    pub size_px:  u16,     // * 64 for subpixel precision
    pub glyph_id: u32,
}

impl GlyphAtlas {
    pub fn get_or_render(&mut self, key: GlyphKey, font: &Font) -> AtlasEntry {
        if let Some(&entry) = self.cache.get(&key) {
            return entry;
        }
        let bitmap = font.rasterize(key.glyph_id, key.size_px as f32 / 64.0);
        let uv = self.packer.pack(bitmap.width + 2, bitmap.height + 2); // 1px padding
        self.upload_glyph(&bitmap, uv);
        let entry = AtlasEntry { uv_rect: uv, offset: bitmap.bearing, advance: bitmap.advance };
        self.cache.insert(key, entry);
        entry
    }
}
```

## 4.3 Subpixel Rendering (ClearType-style)

For RGB LCD screens, render at 3× horizontal resolution using R, G, B subpixels independently, then filter:

```rust
pub fn render_subpixel_glyph(
    bitmap: &GlyphBitmap3x,  // 3× width coverage
    dst: &mut BackBuffer,
    x: i32, y: i32,
    fg: Color, bg: Color,
) {
    // LCD filter weights (FreeType default)
    const W: [f32; 5] = [0.0, 1.0/5.0, 3.0/5.0, 1.0/5.0, 0.0];
    // Apply horizontal filter, composite with gamma correction
}
```

## 4.4 Unicode and Text Shaping

Full text shaping (required for Arabic, Hebrew, Indic scripts) is complex. The minimal viable path:

1. **ASCII + Latin Extended:** direct glyph index from codepoint
2. **Unicode BMP:** use `cmap` table (format 4) in TTF
3. **Emoji:** use a color emoji font (CBDT/CBLC or COLRv1 tables)
4. **Bidirectional text:** implement Unicode BiDi algorithm (UBA)
5. **Complex scripts:** defer to HarfBuzz-style shaping (Phase 3+)

```rust
pub trait TextShaper {
    fn shape(&self, text: &str, font: &Font, size: f32) -> ShapedRun;
}

pub struct ShapedRun {
    glyphs:    ArrayVec<ShapedGlyph, 256>,
    total_advance: f32,
}

pub struct ShapedGlyph {
    pub glyph_id: u32,
    pub x_offset: f32,
    pub y_offset: f32,
    pub x_advance: f32,
}
```

## 4.5 Syntax Highlighting

Syntax highlighting is tokenization + color mapping — entirely separable from rendering:

```rust
pub struct Highlighter {
    language: Language,
}

pub struct HighlightedSpan {
    pub start: usize,    // byte offset in source
    pub end:   usize,
    pub token: TokenKind,
}

#[derive(Clone, Copy)]
pub enum TokenKind {
    Keyword, Type, Function, String, Comment,
    Number, Operator, Punctuation, Variable,
    Macro, Lifetime, Attribute, Plain,
}

impl Highlighter {
    pub fn highlight<'src>(&self, src: &'src str) -> impl Iterator<Item = HighlightedSpan> + 'src {
        // Regex-free tokenizer: state machine over bytes
        SyntaxIterator::new(src, self.language)
    }
}

// Token → color mapping via Theme
impl Theme {
    pub fn color_for(&self, token: TokenKind) -> Color {
        match token {
            TokenKind::Keyword  => self.keyword_color,
            TokenKind::String   => self.string_color,
            TokenKind::Comment  => self.comment_color,
            // ...
        }
    }
}
```

---

# 5. Animation Engine

## 5.1 Architecture

```
                  ┌─────────────────┐
 Widget code ─────►  AnimationSystem │
                  └────────┬────────┘
                           │ ticks via frame delta
                 ┌─────────▼──────────┐
                 │   AnimationTimeline │
                 │  (arena of tracks)  │
                 └─────────┬──────────┘
                           │
            ┌──────────────▼──────────────┐
            │         Track<T>            │
            │  ┌──────────────────────┐   │
            │  │  Keyframe  Keyframe  │   │
            │  │  t=0.0s    t=0.3s   │   │
            │  │  value=0   value=1  │   │
            │  └──────────────────────┘   │
            │  interpolator: EaseInOut    │
            └─────────────────────────────┘
                           │
                    evaluated value
                           │
                    ┌──────▼──────┐
                    │  Widget Prop │  (opacity, x, scale, etc.)
                    └─────────────┘
```

## 5.2 Timeline and Keyframes

```rust
pub struct AnimationSystem {
    tracks:   ArenaVec<AnyTrack>,
    clock:    f64,              // seconds since boot
    last_tick: f64,
}

pub struct Track<T: Lerp> {
    pub id:        TrackId,
    pub target:    PropertyTarget,
    pub keyframes: ArrayVec<Keyframe<T>, 16>,
    pub state:     PlayState,
    pub repeat:    RepeatMode,
}

pub struct Keyframe<T> {
    pub time:         f32,
    pub value:        T,
    pub easing:       Easing,
}

#[derive(Clone, Copy)]
pub enum Easing {
    Linear,
    EaseIn,
    EaseOut,
    EaseInOut,
    CubicBezier(f32, f32, f32, f32),   // p1, p2 control points
    Spring { stiffness: f32, damping: f32 },
    Steps(u32, StepPosition),
}

impl AnimationSystem {
    pub fn tick(&mut self, now: f64) {
        let dt = (now - self.last_tick) as f32;
        self.last_tick = now;

        for track in &mut self.tracks {
            track.advance(dt);
            // Write evaluated value into target property
            let value = track.sample();
            track.target.apply(value);
        }
    }
}
```

## 5.3 Interpolation

```rust
pub trait Lerp: Copy {
    fn lerp(a: Self, b: Self, t: f32) -> Self;
}

impl Lerp for f32 {
    fn lerp(a: f32, b: f32, t: f32) -> f32 { a + (b - a) * t }
}

impl Lerp for Color {
    fn lerp(a: Color, b: Color, t: f32) -> Color {
        // Lerp in linear light, not gamma-encoded sRGB
        Color {
            r: lerp_u8_linear(a.r, b.r, t),
            g: lerp_u8_linear(a.g, b.g, t),
            b: lerp_u8_linear(a.b, b.b, t),
            a: lerp_u8_linear(a.a, b.a, t),
        }
    }
}

fn lerp_u8_linear(a: u8, b: u8, t: f32) -> u8 {
    // sRGB → linear → lerp → sRGB
    let la = srgb_to_linear(a);
    let lb = srgb_to_linear(b);
    linear_to_srgb(la + (lb - la) * t)
}
```

## 5.4 Cubic Bézier Easing

CSS `cubic-bezier()` is the industry standard. Implement via Newton's method:

```rust
pub fn cubic_bezier(p1x: f32, p1y: f32, p2x: f32, p2y: f32, t: f32) -> f32 {
    // Sample X coordinate of cubic bezier to find parameter s
    let s = find_s_for_x(p1x, p2x, t);
    // Evaluate Y at parameter s
    sample_y(p1y, p2y, s)
}

fn sample_y(p1y: f32, p2y: f32, t: f32) -> f32 {
    let mt = 1.0 - t;
    3.0 * mt * mt * t * p1y + 3.0 * mt * t * t * p2y + t * t * t
}

fn find_s_for_x(p1x: f32, p2x: f32, x: f32) -> f32 {
    let mut s = x; // initial guess
    for _ in 0..8 {  // Newton iterations
        let sample = sample_x(p1x, p2x, s);
        let deriv  = sample_x_deriv(p1x, p2x, s);
        if deriv.abs() < 1e-6 { break; }
        s -= (sample - x) / deriv;
    }
    s.clamp(0.0, 1.0)
}
```

## 5.5 Spring Animation

Spring physics produces the "bouncy" feel used extensively in macOS and iOS:

```rust
pub struct SpringState {
    pub value:    f32,
    pub velocity: f32,
    pub target:   f32,
    pub stiffness: f32,  // k: higher = stiffer spring (e.g., 200.0)
    pub damping:   f32,  // c: higher = more damping (e.g., 20.0)
    pub mass:      f32,  // m: usually 1.0
}

impl SpringState {
    pub fn tick(&mut self, dt: f32) {
        // F = -k*(x - target) - c*v
        // a = F / m
        let displacement = self.value - self.target;
        let spring_force = -self.stiffness * displacement;
        let damping_force = -self.damping * self.velocity;
        let acceleration = (spring_force + damping_force) / self.mass;

        // Semi-implicit Euler integration
        self.velocity += acceleration * dt;
        self.value    += self.velocity * dt;
    }

    pub fn is_at_rest(&self) -> bool {
        (self.value - self.target).abs() < 0.01
            && self.velocity.abs() < 0.01
    }
}
```

## 5.6 Particle Engine

```rust
pub struct Particle {
    pub pos:      [f32; 2],
    pub vel:      [f32; 2],
    pub color:    Color,
    pub life:     f32,      // 0.0 = dead
    pub size:     f32,
}

pub struct ParticleSystem {
    particles: ArrayVec<Particle, 2048>,
    emitter:   EmitterConfig,
}

pub struct EmitterConfig {
    pub rate:         f32,         // particles per second
    pub spawn_rect:   Rect,
    pub vel_range:    [[f32; 2]; 2], // [min_vel, max_vel]
    pub life_range:   [f32; 2],
    pub color_start:  Color,
    pub color_end:    Color,
    pub gravity:      [f32; 2],
}

impl ParticleSystem {
    pub fn tick(&mut self, dt: f32) {
        // Age and kill particles
        self.particles.retain_mut(|p| {
            p.life -= dt;
            p.vel[0] += self.emitter.gravity[0] * dt;
            p.vel[1] += self.emitter.gravity[1] * dt;
            p.pos[0] += p.vel[0] * dt;
            p.pos[1] += p.vel[1] * dt;
            p.life > 0.0
        });

        // Emit new particles
        let to_spawn = (self.emitter.rate * dt) as usize;
        for _ in 0..to_spawn {
            if self.particles.len() < self.particles.capacity() {
                self.particles.push(self.emitter.spawn());
            }
        }
    }
}
```

## 5.7 Starfield / Depth Effect

Common in terminal/hacker UIs (like Warp, Ghostty):

```rust
pub struct Star {
    x: f32, y: f32,    // -1.0..1.0 normalized
    z: f32,            // depth: 0.0 (far) to 1.0 (close)
    brightness: f32,
}

pub struct Starfield {
    stars: ArrayVec<Star, 512>,
    speed: f32,
}

impl Starfield {
    pub fn tick(&mut self, dt: f32, width: u32, height: u32, buf: &mut BackBuffer) {
        for star in &mut self.stars {
            star.z += self.speed * dt;  // move toward camera
            if star.z >= 1.0 {
                *star = Star::random_far();  // respawn at distance
            }

            // Perspective projection
            let px = (star.x / (1.0 - star.z) * 0.5 + 0.5) * width as f32;
            let py = (star.y / (1.0 - star.z) * 0.5 + 0.5) * height as f32;
            let size = (star.z * star.z * 3.0).max(1.0);

            let alpha = (star.brightness * star.z * 255.0) as u8;
            let color = Color { r: 255, g: 255, b: 255, a: alpha };
            buf.fill_circle(px as i32, py as i32, size as i32, color);
        }
    }
}
```

---

# 6. Widget Framework

## 6.1 Retained vs. Immediate Mode

| Approach | Retained Mode | Immediate Mode |
|---|---|---|
| State ownership | Framework owns tree | Application owns state |
| Diffing | Virtual DOM / dirty flags | None — redraws every frame |
| Complexity | Higher | Lower |
| Performance | Better for static UI | Better for dynamic/game-like |
| Examples | Qt, GTK, SwiftUI | Dear ImGui, egui |

**Recommendation for ANKH:** A **hybrid** approach — retained-mode widget tree with an immediate-mode *draw API*. The tree handles focus, layout, events, and dirty tracking. The immediate API handles rendering. This is the model used by Flutter and SwiftUI.

## 6.2 Widget Trait

```rust
pub trait Widget {
    fn id(&self) -> WidgetId;
    fn layout(&mut self, constraint: Constraint) -> Size;
    fn draw(&self, canvas: &mut Canvas, rect: Rect);
    fn handle_event(&mut self, event: &Event) -> EventResponse;
    fn children(&self) -> &[Box<dyn Widget>] { &[] }
    fn children_mut(&mut self) -> &mut [Box<dyn Widget>] { &mut [] }

    // Dirty tracking
    fn is_dirty(&self) -> bool;
    fn mark_dirty(&mut self);
    fn clear_dirty(&mut self);
}

pub struct Constraint {
    pub min_width:  f32,
    pub max_width:  f32,
    pub min_height: f32,
    pub max_height: f32,
}

pub struct Size { pub width: f32, pub height: f32 }
```

## 6.3 Layout Engine

Implement **Flexbox-inspired** layout as the primary layout model. It handles the vast majority of UI layouts and is well-specified:

```rust
pub struct FlexContainer {
    pub direction:   FlexDirection,   // Row, Column
    pub wrap:        FlexWrap,
    pub justify:     Justify,         // Start, Center, End, SpaceBetween, SpaceAround
    pub align:       Align,           // Start, Center, End, Stretch
    pub gap:         f32,
    pub padding:     Edges,
    children:        Vec<FlexItem>,
}

pub struct FlexItem {
    pub widget: Box<dyn Widget>,
    pub flex_grow:   f32,     // how much to grow
    pub flex_shrink: f32,     // how much to shrink
    pub flex_basis:  f32,     // initial size
    pub align_self:  Option<Align>,
}

impl FlexContainer {
    pub fn solve_layout(&mut self, available: Size) -> Vec<Rect> {
        // 1. Compute hypothetical sizes (flex_basis or content size)
        // 2. Determine free space after all bases
        // 3. Grow / shrink items proportionally to fill free space
        // 4. Position items according to justify/align
        // Full Flexbox spec in ~200 lines of arithmetic
    }
}
```

## 6.4 Core Widget Implementations

### TextBox / Input Field

```rust
pub struct TextBox {
    buffer:      String,         // alloc — text content
    cursor_pos:  usize,          // byte offset
    selection:   Option<(usize, usize)>,
    scroll_x:    f32,
    blink_timer: f32,
    focused:     bool,
    placeholder: &'static str,
    on_change:   Option<Box<dyn Fn(&str)>>,
    on_submit:   Option<Box<dyn Fn(&str)>>,
}

impl Widget for TextBox {
    fn draw(&self, canvas: &mut Canvas, rect: Rect) {
        // Background
        canvas.fill_rrect(rect, 4.0, self.theme.input_bg);

        // Border (highlighted when focused)
        let border_color = if self.focused {
            self.theme.accent
        } else {
            self.theme.input_border
        };
        canvas.stroke_rrect(rect, 4.0, 1.0, border_color);

        // Text content
        let text_rect = rect.inset(8.0, 4.0);
        let display_text = if self.buffer.is_empty() {
            self.placeholder
        } else {
            &self.buffer
        };

        canvas.draw_text(display_text, text_rect, &self.font, self.theme.text);

        // Cursor
        if self.focused && self.blink_timer % 1.0 < 0.5 {
            let cursor_x = self.cursor_x_for_pos(self.cursor_pos);
            canvas.fill_rect(
                Rect::new(text_rect.x + cursor_x, text_rect.y, 2, text_rect.h),
                self.theme.cursor_color,
            );
        }

        // Selection highlight
        if let Some((s, e)) = self.selection {
            let sel_rect = self.selection_rect(s, e, text_rect);
            canvas.fill_rect(sel_rect, self.theme.selection_bg);
        }
    }

    fn handle_event(&mut self, event: &Event) -> EventResponse {
        match event {
            Event::KeyPress(key) => self.handle_key(*key),
            Event::TextInput(ch) => self.insert_char(*ch),
            Event::MouseClick { pos, .. } => self.handle_click(*pos),
            Event::MouseDrag { .. }       => self.handle_drag(event),
            _ => EventResponse::Ignored,
        }
    }
}
```

### ScrollView

```rust
pub struct ScrollView {
    content:     Box<dyn Widget>,
    scroll_x:    f32,
    scroll_y:    f32,
    content_size: Size,
    view_rect:   Rect,
    momentum:    [f32; 2],     // scroll physics
    scrollbars:  ScrollbarStyle,
}

impl ScrollView {
    pub fn tick(&mut self, dt: f32) {
        // Momentum scrolling: exponential decay
        const FRICTION: f32 = 0.85;
        let decay = FRICTION.powf(dt * 60.0);
        self.momentum[0] *= decay;
        self.momentum[1] *= decay;
        self.scroll_x += self.momentum[0] * dt;
        self.scroll_y += self.momentum[1] * dt;
        self.clamp_scroll();
    }

    fn clamp_scroll(&mut self) {
        let max_x = (self.content_size.width  - self.view_rect.w as f32).max(0.0);
        let max_y = (self.content_size.height - self.view_rect.h as f32).max(0.0);
        self.scroll_x = self.scroll_x.clamp(0.0, max_x);
        self.scroll_y = self.scroll_y.clamp(0.0, max_y);
    }
}
```

### Terminal Widget

The terminal widget is critical for ANKH — it must support VT100/ANSI escape sequences, scrollback buffer, and selection:

```rust
pub struct TerminalWidget {
    cols:         usize,
    rows:         usize,
    cells:        Vec<TermCell>,           // cols*rows grid
    scrollback:   VecDeque<Vec<TermCell>>, // up to 10,000 lines
    cursor:       TermCursor,
    vt_parser:    VtParser,               // ANSI/VT state machine
    selection:    Option<TermSelection>,
    font:         MonoFont,
    cell_w:       u32,
    cell_h:       u32,
}

#[derive(Clone, Copy, Default)]
pub struct TermCell {
    pub ch:      char,
    pub fg:      TermColor,
    pub bg:      TermColor,
    pub attrs:   CellAttrs,   // bold, italic, underline, blink, reverse
}

#[derive(Clone, Copy)]
pub enum TermColor {
    Default,
    Indexed(u8),    // 256-color palette
    Rgb(u8, u8, u8),
}

impl TerminalWidget {
    pub fn write_bytes(&mut self, data: &[u8]) {
        for &byte in data {
            match self.vt_parser.advance(byte) {
                VtAction::Print(ch)           => self.print_char(ch),
                VtAction::Execute(ctrl)       => self.execute_control(ctrl),
                VtAction::CsiDispatch(params, cmd) => self.csi_dispatch(&params, cmd),
                VtAction::OscDispatch(params) => self.osc_dispatch(&params),
                VtAction::None                => {}
            }
        }
    }
}
```

### Code Editor Widget

```rust
pub struct CodeEditor {
    rope:         Rope,              // gap buffer or rope for large files
    cursor:       Cursor,
    selections:   ArrayVec<Selection, 16>,  // multi-cursor support
    highlighter:  Highlighter,
    highlight_cache: LineCache<Vec<HighlightedSpan>>,
    scroll:       [f32; 2],
    font:         MonoFont,
    line_numbers: bool,
    soft_wrap:    bool,
}

// Rope: efficient O(log n) insert/delete for large text
pub struct Rope {
    root: Option<Box<RopeNode>>,
    len:  usize,
}
```

---

# 7. Window Manager & Compositor

## 7.1 Architecture

```
┌────────────────────────────────────────────────────────────┐
│                     Desktop                                │
│  ┌────────────────────────────────────────────────────┐   │
│  │                  Window Manager                    │   │
│  │                                                    │   │
│  │  Z-Order Stack:                                    │   │
│  │  [0] Desktop Background (bottom)                  │   │
│  │  [1] App Window A                                  │   │
│  │  [2] App Window B (focused)                       │   │
│  │  [3] Tooltip Layer                                 │   │
│  │  [4] Notification Layer                           │   │
│  │  [5] Cursor (top)                                 │   │
│  └─────────────────────┬──────────────────────────────┘   │
│                        │ layer bitmaps                     │
│  ┌─────────────────────▼──────────────────────────────┐   │
│  │                  Compositor                        │   │
│  │  Blends all layers, applies effects, outputs to   │   │
│  │  back buffer                                      │   │
│  └─────────────────────┬──────────────────────────────┘   │
│                        │                                   │
│                  Back Buffer → Front Buffer               │
└────────────────────────────────────────────────────────────┘
```

## 7.2 Window Structure

```rust
pub struct Window {
    pub id:       WindowId,
    pub title:    String,
    pub rect:     Rect,
    pub min_size: Size,
    pub max_size: Option<Size>,
    pub state:    WindowState,
    pub style:    WindowStyle,
    pub layer:    u32,            // z-order
    pub opacity:  f32,

    // Per-window backing store (off-screen buffer)
    pub surface:  Surface,

    // Decoration
    pub decorations: WindowDecorations,

    // Content
    pub root_widget: Box<dyn Widget>,

    // Shadow
    pub shadow:   ShadowParams,
}

#[derive(Clone, Copy, PartialEq)]
pub enum WindowState {
    Normal,
    Minimized,
    Maximized,
    Fullscreen,
    Tiled(TilePosition),
}

pub struct WindowDecorations {
    pub title_bar_height: u32,
    pub border_width:     u32,
    pub corner_radius:    f32,
    pub close_btn:        Button,
    pub min_btn:          Button,
    pub max_btn:          Button,
}
```

## 7.3 Compositor

The compositor is responsible for blending all window surfaces into the final frame. It uses dirty tracking to avoid re-compositing unchanged regions:

```rust
pub struct Compositor {
    layers:       Vec<Layer>,
    damage:       DirtyRegion,
    back_buffer:  BackBuffer,
}

pub struct Layer {
    pub window_id: Option<WindowId>,
    pub surface:   Surface,        // off-screen pixel buffer
    pub rect:      Rect,           // position in screen space
    pub opacity:   f32,
    pub blur:      Option<BlurParams>,
    pub shadow:    Option<ShadowParams>,
}

impl Compositor {
    pub fn composite_frame(&mut self) {
        // Sort layers by z-order
        self.layers.sort_by_key(|l| l.z_order);

        // For each dirty rect, composite all layers that intersect it
        for dirty_rect in self.damage.iter_rects() {
            self.back_buffer.fill_rect(*dirty_rect, self.desktop_bg);

            for layer in &self.layers {
                if !layer.rect.intersects(*dirty_rect) { continue; }

                let src_rect = dirty_rect.intersect(layer.rect);
                let dst_rect = src_rect;

                if layer.opacity < 1.0 {
                    self.back_buffer.blend_surface_alpha(
                        &layer.surface, src_rect, dst_rect, layer.opacity
                    );
                } else {
                    self.back_buffer.blit_surface(
                        &layer.surface, src_rect, dst_rect
                    );
                }
            }
        }

        self.damage.clear();
    }
}
```

## 7.4 Window Animations

Smooth window animations are essential for a premium feel:

```rust
pub struct WindowAnimator {
    pub open_anim:    Option<WindowOpenAnim>,
    pub close_anim:   Option<WindowCloseAnim>,
    pub move_spring:  Option<[SpringState; 2]>,   // x, y springs
    pub resize_spring: Option<[SpringState; 2]>,  // w, h springs
}

pub struct WindowOpenAnim {
    pub progress: f32,     // 0.0 → 1.0
    pub style:    OpenStyle,
}

pub enum OpenStyle {
    ScaleUp   { origin: Point },   // macOS-style: scale from dock icon
    FadeIn,
    SlideIn   { direction: Direction },
    Zoom,                           // Windows-style: zoom from center
}

impl WindowAnimator {
    pub fn draw_with_animation(&self, window: &Window, canvas: &mut Canvas) {
        if let Some(anim) = &self.open_anim {
            let t = ease_out_expo(anim.progress);
            match anim.style {
                OpenStyle::ScaleUp { origin } => {
                    let scale = 0.7 + t * 0.3;
                    let alpha = t;
                    canvas.push_transform(Transform::scale_from(scale, origin));
                    canvas.push_alpha((alpha * 255.0) as u8);
                    window.draw(canvas);
                    canvas.pop_alpha();
                    canvas.pop_transform();
                }
                OpenStyle::FadeIn => {
                    canvas.push_alpha((t * 255.0) as u8);
                    window.draw(canvas);
                    canvas.pop_alpha();
                }
                _ => window.draw(canvas),
            }
        } else {
            window.draw(canvas);
        }
    }
}
```

## 7.5 Blur / Frosted Glass Effect

Blurring what's behind a window (frosted glass — used by macOS, Windows 11, Ghostty) is expensive in software but achievable for small regions:

```rust
pub fn blur_region(
    compositor_snapshot: &BackBuffer,
    rect: Rect,
    radius: f32,
    dst: &mut BackBuffer,
) {
    // Downsample → blur → upsample (much faster than full-res blur)
    let scale = 4u32;
    let small_w = (rect.w / scale).max(1);
    let small_h = (rect.h / scale).max(1);

    // Downsample 4×4 average
    let mut small = SmallBuffer::new(small_w, small_h);
    downsample_4x(&compositor_snapshot, rect, &mut small);

    // Gaussian blur at small size (cheap)
    let small_radius = radius / scale as f32;
    gaussian_blur(&mut small, small_radius);

    // Upsample back with bilinear interpolation
    upsample_bilinear(&small, dst, rect);
}
```

## 7.6 Focus Management

```rust
pub struct FocusManager {
    focused_window: Option<WindowId>,
    focus_order:    VecDeque<WindowId>,  // MRU order
    keyboard_focus: Option<WidgetId>,    // within focused window
}

impl FocusManager {
    pub fn focus_window(&mut self, id: WindowId, windows: &mut WindowMap) {
        if let Some(prev) = self.focused_window {
            if let Some(w) = windows.get_mut(prev) {
                w.set_focused(false);
                w.mark_dirty(); // repaint title bar
            }
        }
        self.focused_window = Some(id);
        self.focus_order.retain(|&w| w != id);
        self.focus_order.push_front(id);
        if let Some(w) = windows.get_mut(id) {
            w.set_focused(true);
            w.mark_dirty();
        }
    }

    pub fn focus_next(&mut self, windows: &mut WindowMap) {
        if let Some(&next) = self.focus_order.get(1) {
            self.focus_window(next, windows);
        }
    }
}
```

---

# 8. Event System

## 8.1 Input Architecture

```
Hardware IRQs:
  PS/2 Keyboard IRQ1   ──► KeyboardDriver ──► raw scancodes
  PS/2 Mouse    IRQ12  ──► MouseDriver    ──► raw delta/buttons
  USB           xHCI   ──► UsbHidDriver   ──► HID reports
                                │
                                ▼
                      ┌──────────────────┐
                      │   Input Manager  │
                      │                  │
                      │ • Scancode→Key   │
                      │ • Mouse abs pos  │
                      │ • Gesture detect │
                      └────────┬─────────┘
                               │ Event
                               ▼
                      ┌──────────────────┐
                      │   Event Queue    │  ← lock-free ring buffer
                      └────────┬─────────┘
                               │
                               ▼
                      ┌──────────────────┐
                      │  Event Dispatch  │
                      │                  │
                      │ • Hit testing    │
                      │ • Focus routing  │
                      │ • Bubble/capture │
                      └────────┬─────────┘
                               │
                         Target Widget
```

## 8.2 Event Types

```rust
#[derive(Clone)]
pub enum Event {
    // Keyboard
    KeyPress   { key: Key, modifiers: Modifiers, repeat: bool },
    KeyRelease { key: Key, modifiers: Modifiers },
    TextInput  { ch: char },

    // Mouse
    MouseMove    { pos: Point, delta: Point },
    MousePress   { pos: Point, button: MouseButton, modifiers: Modifiers },
    MouseRelease { pos: Point, button: MouseButton },
    MouseScroll  { pos: Point, delta: [f32; 2], source: ScrollSource },
    MouseEnter   { pos: Point },
    MouseLeave,

    // Touch
    TouchBegin  { id: u32, pos: Point },
    TouchMove   { id: u32, pos: Point, delta: Point },
    TouchEnd    { id: u32, pos: Point },

    // Gamepad
    GamepadButton { id: u32, button: GamepadButton, pressed: bool },
    GamepadAxis   { id: u32, axis: GamepadAxis, value: f32 },

    // Window / Focus
    WindowResize  { new_size: Size },
    WindowClose,
    FocusGained,
    FocusLost,

    // System
    Quit,
}

#[derive(Clone, Copy, Default)]
pub struct Modifiers {
    pub ctrl:  bool,
    pub alt:   bool,
    pub shift: bool,
    pub super_key: bool,
}
```

## 8.3 Keyboard Scancodes to Keys

```rust
// PS/2 Set 2 scancode translation
pub fn scancode_to_key(scan: u8, extended: bool) -> Option<Key> {
    if extended {
        match scan {
            0x48 => Some(Key::ArrowUp),
            0x50 => Some(Key::ArrowDown),
            0x4B => Some(Key::ArrowLeft),
            0x4D => Some(Key::ArrowRight),
            0x1C => Some(Key::NumpadEnter),
            0x35 => Some(Key::NumpadSlash),
            // ...
        }
    } else {
        match scan {
            0x01 => Some(Key::Escape),
            0x1C => Some(Key::Return),
            0x0E => Some(Key::Backspace),
            0x0F => Some(Key::Tab),
            0x39 => Some(Key::Space),
            0x3B..=0x44 => Some(Key::F((scan - 0x3A) as u8)),
            // Letter keys (layout-independent)
            0x10 => Some(Key::Q),
            // ...
        }
    }
}
```

## 8.4 Event Propagation

Implement bubble/capture phase similar to the DOM event model:

```rust
pub enum EventPhase { Capture, Target, Bubble }

pub struct EventResponse {
    pub consumed: bool,
    pub request_focus: bool,
    pub cursor: Option<CursorIcon>,
}

impl WidgetTree {
    pub fn dispatch_mouse_event(&mut self, event: &Event) {
        let pos = event.mouse_pos();

        // Hit test: find deepest widget at position
        let target_path = self.hit_test(pos);

        // Capture phase (root → target)
        for &widget_id in &target_path {
            let widget = self.get_mut(widget_id);
            let resp = widget.handle_event_capture(event);
            if resp.consumed { return; }
        }

        // Target + bubble phase (target → root)
        for &widget_id in target_path.iter().rev() {
            let widget = self.get_mut(widget_id);
            let resp = widget.handle_event(event);
            if resp.consumed { return; }
        }
    }

    pub fn hit_test(&self, pos: Point) -> Vec<WidgetId> {
        // Recursively find all widgets under cursor, from leaf to root
        let mut path = Vec::new();
        self.hit_test_node(self.root, pos, &mut path);
        path
    }
}
```

---

# 9. Shell Design

## 9.1 Architecture

The ANKH shell is both a kernel-integrated shell (like your existing work) and a graphical terminal application built on the TerminalWidget:

```
┌─────────────────────────────────────────────────────────┐
│                  Graphical Shell App                    │
│  ┌──────────────────┐  ┌───────────────────────────┐   │
│  │   TerminalWidget │  │     Tab Bar               │   │
│  │   (rendering)    │  │  [Shell] [Editor] [Files] │   │
│  └──────────────────┘  └───────────────────────────┘   │
│            │                                            │
│  ┌─────────▼────────────────────────────────────────┐  │
│  │              Shell Engine                        │  │
│  │                                                  │  │
│  │  ┌──────────────┐   ┌──────────────┐             │  │
│  │  │  Line Editor │   │  Command DB  │             │  │
│  │  │  (readline)  │   │  (history)   │             │  │
│  │  └──────────────┘   └──────────────┘             │  │
│  │  ┌──────────────┐   ┌──────────────┐             │  │
│  │  │  Completer   │   │  Highlighter │             │  │
│  │  │  (async)     │   │  (real-time) │             │  │
│  │  └──────────────┘   └──────────────┘             │  │
│  └────────────────────────────┬─────────────────────┘  │
│                               │                        │
│  ┌────────────────────────────▼─────────────────────┐  │
│  │              Command Executor                    │  │
│  │  Pipe resolver, redirects, job control           │  │
│  └──────────────────────────────────────────────────┘  │
└─────────────────────────────────────────────────────────┘
```

## 9.2 Line Editor (Readline Equivalent)

```rust
pub struct LineEditor {
    buffer:      String,
    cursor:      usize,
    history:     CommandHistory,
    history_idx: Option<usize>,
    completion:  CompletionState,
    prompt:      String,
    syntax_hl:   ShellHighlighter,
}

pub struct CommandHistory {
    entries: VecDeque<String>,
    max_len: usize,
    search:  Option<HistorySearch>,
}

impl LineEditor {
    pub fn handle_key(&mut self, key: Key, mods: Modifiers) -> LineEditAction {
        match (key, mods) {
            (Key::Return, _)              => LineEditAction::Submit,
            (Key::Backspace, _)           => { self.delete_back(); LineEditAction::Continue }
            (Key::Delete, _)              => { self.delete_fwd(); LineEditAction::Continue }
            (Key::ArrowLeft, m) if m.ctrl => { self.move_word_left(); LineEditAction::Continue }
            (Key::ArrowRight, m) if m.ctrl => { self.move_word_right(); LineEditAction::Continue }
            (Key::ArrowUp, _)             => { self.history_prev(); LineEditAction::Continue }
            (Key::ArrowDown, _)           => { self.history_next(); LineEditAction::Continue }
            (Key::Tab, _)                 => { self.complete(); LineEditAction::Continue }
            (Key::R, m) if m.ctrl         => { self.history_search(); LineEditAction::Continue }
            (Key::C, m) if m.ctrl         => LineEditAction::Interrupt,
            (Key::D, m) if m.ctrl         => LineEditAction::Eof,
            (Key::L, m) if m.ctrl         => LineEditAction::Clear,
            (Key::A, m) if m.ctrl         => { self.cursor = 0; LineEditAction::Continue }
            (Key::E, m) if m.ctrl         => { self.cursor = self.buffer.len(); LineEditAction::Continue }
            _ => LineEditAction::Continue,
        }
    }
}
```

## 9.3 Autocomplete

```rust
pub struct Completer {
    commands: &'static [&'static str],
    fs:       &'static dyn Filesystem,
}

impl Completer {
    pub fn complete(&self, line: &str, cursor: usize) -> Vec<Completion> {
        let word = Self::word_at(line, cursor);
        let mut results = Vec::new();

        if word.starts_with('/') || word.starts_with('.') {
            // Path completion
            self.complete_path(word, &mut results);
        } else if !line[..cursor].contains(' ') {
            // Command completion (first word)
            self.complete_command(word, &mut results);
        } else {
            // Argument completion (context-aware)
            let cmd = line.split_whitespace().next().unwrap_or("");
            self.complete_args(cmd, word, &mut results);
        }

        results
    }

    fn complete_path(&self, prefix: &str, out: &mut Vec<Completion>) {
        let (dir, file_prefix) = Self::split_path(prefix);
        if let Ok(entries) = self.fs.read_dir(dir) {
            for entry in entries {
                if entry.name().starts_with(file_prefix) {
                    out.push(Completion {
                        text: entry.name().to_owned(),
                        kind: if entry.is_dir() {
                            CompletionKind::Directory
                        } else {
                            CompletionKind::File
                        },
                    });
                }
            }
        }
    }
}
```

## 9.4 Rich Output & Markdown Rendering

Shell commands output rich content beyond plain text:

```rust
pub enum RichOutput {
    Plain(String),
    Markdown(String),
    Table(TableData),
    Json(String),
    Image(ImageData),
    Progress(ProgressBar),
    AnsiEscaped(String),
}

// Inline Markdown renderer for shell output
pub struct MarkdownRenderer {
    theme: &'static Theme,
}

impl MarkdownRenderer {
    pub fn render(&self, md: &str, canvas: &mut Canvas, rect: Rect) {
        let mut y = rect.y as f32;
        for block in parse_markdown_blocks(md) {
            match block {
                Block::Heading(level, text) => {
                    let size = match level { 1 => 24.0, 2 => 20.0, _ => 16.0 };
                    canvas.draw_text_styled(text, rect.x as f32, y, size, self.theme.heading);
                    y += size * 1.5;
                }
                Block::Paragraph(spans) => {
                    y += self.render_spans(spans, canvas, rect.x as f32, y, rect.w as f32);
                }
                Block::CodeBlock(lang, code) => {
                    y += self.render_code(lang, code, canvas, rect.x as f32, y, rect.w as f32);
                }
                Block::List(items) => {
                    y += self.render_list(items, canvas, rect.x as f32, y, rect.w as f32);
                }
            }
        }
    }
}
```

---

# 10. GPU Acceleration Roadmap

## 10.1 Architecture for Future GPU Support

The software renderer is designed so the GPU path is a *replacement for the rasterization stage* — the draw command encoding, render graph, and widget system remain unchanged:

```
Current (Software):
  Widget → DrawCmd → RenderGraph → [SoftwareRasterizer] → BackBuffer → Framebuffer

Future (GPU):
  Widget → DrawCmd → RenderGraph → [GpuCommandEncoder] → GPU → Framebuffer
```

## 10.2 PCI Device Discovery

```rust
pub struct PciDevice {
    pub bus:      u8,
    pub device:   u8,
    pub function: u8,
    pub vendor_id: u16,
    pub device_id: u16,
    pub class:    u8,
    pub subclass: u8,
    pub bars:     [Bar; 6],
}

// Known GPU vendor IDs
pub const INTEL_VENDOR:  u16 = 0x8086;
pub const AMD_VENDOR:    u16 = 0x1002;
pub const NVIDIA_VENDOR: u16 = 0x10DE;

// Class 0x03 = Display Controller
// Subclass 0x00 = VGA compatible, 0x80 = Other

pub fn enumerate_gpus(pci: &PciBus) -> Vec<PciDevice> {
    pci.enumerate()
       .filter(|d| d.class == 0x03)
       .collect()
}
```

## 10.3 VirtIO GPU (Immediate Priority for QEMU)

VirtIO GPU is the fastest path to hardware acceleration in your current QEMU environment:

```rust
// VirtIO GPU commands
pub const VIRTIO_GPU_CMD_GET_DISPLAY_INFO:    u32 = 0x0100;
pub const VIRTIO_GPU_CMD_RESOURCE_CREATE_2D:  u32 = 0x0101;
pub const VIRTIO_GPU_CMD_RESOURCE_UNREF:      u32 = 0x0102;
pub const VIRTIO_GPU_CMD_SET_SCANOUT:         u32 = 0x0103;
pub const VIRTIO_GPU_CMD_RESOURCE_FLUSH:      u32 = 0x0104;
pub const VIRTIO_GPU_CMD_TRANSFER_TO_HOST_2D: u32 = 0x0105;
pub const VIRTIO_GPU_CMD_RESOURCE_ATTACH_BACKING: u32 = 0x0106;

pub struct VirtioGpu {
    controlq: VirtQueue,
    cursorq:  VirtQueue,
    resource_id_counter: u32,
}

impl VirtioGpu {
    pub fn present_framebuffer(&mut self, fb: &BackBuffer, dirty: &DirtyRegion) {
        for rect in dirty.iter_rects() {
            // 1. Transfer CPU buffer to host resource
            self.transfer_to_host(*rect);
            // 2. Flush to scanout
            self.resource_flush(*rect);
        }
    }
}
```

## 10.4 Software to GPU Transition Strategy

```
Phase 1 (Now): Pure software rendering into UEFI framebuffer
Phase 2 (VirtIO): VirtIO GPU for QEMU acceleration  
Phase 3 (Intel): i915-compatible driver for Intel integrated graphics
  - Map MMIO registers via BAR0
  - Allocate Graphics Translation Table (GTT) memory
  - Submit GPU commands via Ring Buffer
  - Enable hardware cursor, scanout, overlays
Phase 4 (AMD): AMDGPU driver
  - PCIe MMIO registers  
  - Command Processor ring buffers
  - GFX9+ shader ISA for compute shaders
Phase 5 (NVIDIA): Nouveau-equivalent open driver
  - Turing+ (RTX series) via open firmware
  - GSP firmware communication
Phase 6: Unified GPU abstraction API
  - Render API (similar to WebGPU/Metal/DX12 concepts)
  - Backend: Software | VirtIO | Intel | AMD | NVIDIA
```

---

# 11. Memory Architecture

## 11.1 Graphics Memory Layout

```
Kernel Heap (4MB at 0x400000):
┌──────────────────┐ 0x400000
│ Kernel objects   │
│ Widget trees     │
│ Font data        │
├──────────────────┤ 0x600000
│ Glyph Atlas      │ 2048×2048×4 = 16MB → needs separate region
│ (16MB)           │
└──────────────────┘

Extended Graphics Pool (separate region, e.g., 0x2800000):
┌──────────────────┐ 0x2800000
│ Back Buffer A    │ ~8MB (1920×2048×4)
├──────────────────┤ 0x3000000
│ Back Buffer B    │ ~8MB (triple buffer)
├──────────────────┤ 0x3800000
│ Glyph Atlas      │ 16MB (2048×2048×4)
├──────────────────┤ 0x4800000
│ Shadow Buffers   │ 4MB (temporary alpha buffers)
├──────────────────┤ 0x4C00000
│ Window Surfaces  │ Variable (per-window off-screen buffers)
│ (up to 64MB)     │
└──────────────────┘
```

## 11.2 Arena Allocator

All per-frame allocations use a reset arena — zero fragmentation, O(1) allocation, entire frame freed at once:

```rust
pub struct Arena {
    data: Box<[u8]>,
    pos:  usize,
    high_water: usize,
}

impl Arena {
    pub fn alloc<T>(&mut self, val: T) -> &mut T {
        let align = core::mem::align_of::<T>();
        let size  = core::mem::size_of::<T>();
        let aligned = (self.pos + align - 1) & !(align - 1);
        assert!(aligned + size <= self.data.len(), "Arena OOM");
        self.pos = aligned + size;
        self.high_water = self.high_water.max(self.pos);
        unsafe {
            let ptr = self.data.as_mut_ptr().add(aligned) as *mut T;
            ptr.write(val);
            &mut *ptr
        }
    }

    pub fn reset(&mut self) {
        self.pos = 0;
        // high_water retained for diagnostics
    }

    pub fn utilization(&self) -> f32 {
        self.high_water as f32 / self.data.len() as f32
    }
}

// Frame allocator: two arenas, alternating each frame
pub struct FrameArena {
    arenas: [Arena; 2],
    current: usize,
}

impl FrameArena {
    pub fn begin_frame(&mut self) {
        self.current ^= 1;
        self.arenas[self.current].reset();
    }

    pub fn alloc<T>(&mut self, val: T) -> &T {
        self.arenas[self.current].alloc(val)
    }
}
```

## 11.3 Object Pools

Fixed-size pools for frequently allocated objects (particles, draw commands, events):

```rust
pub struct Pool<T, const N: usize> {
    storage:   [MaybeUninit<T>; N],
    free_list: ArrayVec<u16, N>,
}

impl<T, const N: usize> Pool<T, N> {
    pub const fn new() -> Self {
        let mut free = ArrayVec::new();
        let mut i = 0;
        while i < N { free.push(i as u16); i += 1; }
        Self {
            storage: unsafe { MaybeUninit::uninit().assume_init() },
            free_list: free,
        }
    }

    pub fn alloc(&mut self, val: T) -> Option<PoolHandle<T>> {
        let idx = self.free_list.pop()?;
        self.storage[idx as usize].write(val);
        Some(PoolHandle { idx, _phantom: PhantomData })
    }

    pub fn free(&mut self, handle: PoolHandle<T>) {
        unsafe { self.storage[handle.idx as usize].assume_init_drop() };
        self.free_list.push(handle.idx);
    }
}
```

## 11.4 Zero-Copy Rendering

Where possible, avoid copying pixel data. Windows composited by the GPU path reference surfaces directly. In the software path:

```rust
// Instead of copying window contents into compositor buffer then into back buffer,
// composite directly in the blit pass:
pub fn composite_direct(
    windows: &[WindowSurface],
    back_buffer: &mut BackBuffer,
    dirty: &DirtyRegion,
) {
    for rect in dirty.iter_rects() {
        // Clear
        back_buffer.fill_rect(*rect, DESKTOP_BG);

        for window in windows.iter().rev() {  // back to front
            if window.rect.intersects(*rect) {
                let src = rect.intersect(window.rect);
                let dst = src; // same screen coords
                // Direct surface → back_buffer blit (no intermediate)
                back_buffer.blit_from_surface(&window.surface, src, dst, window.opacity);
            }
        }
    }
}
```

---

# 12. Performance Engineering

## 12.1 Frame Budget (60 FPS)

```
Total frame budget: 16.67ms

Breakdown:
├── Input processing:      0.5ms
├── Animation tick:        0.5ms
├── Layout (dirty only):   1.0ms
├── Draw call encoding:    1.0ms
├── Rasterization:         8.0ms  ← largest cost
│   ├── Background:        0.5ms
│   ├── Windows (avg 3):   4.5ms
│   ├── Text:              2.0ms
│   └── Shadows/effects:   1.0ms
├── Compositor blit:       2.0ms
├── Present (dirty blit):  1.5ms
└── Slack / overhead:      2.17ms
```

## 12.2 SIMD for Scanline Fill

```rust
#[cfg(target_feature = "avx2")]
pub unsafe fn fill_rect_avx2(
    dst:   *mut u32,
    stride: usize,
    rect:  Rect,
    color: u32,
) {
    use core::arch::x86_64::*;
    let color_vec = _mm256_set1_epi32(color as i32);

    for y in rect.y..rect.y + rect.h {
        let row = dst.add(y as usize * stride + rect.x as usize);
        let mut x = 0usize;
        let w = rect.w as usize;

        // 8 pixels per iteration (AVX2: 256 bits / 32 bits = 8)
        while x + 8 <= w {
            _mm256_storeu_si256(row.add(x) as *mut __m256i, color_vec);
            x += 8;
        }
        // 4 pixels
        if x + 4 <= w {
            let sse_color = _mm_set1_epi32(color as i32);
            _mm_storeu_si128(row.add(x) as *mut __m128i, sse_color);
            x += 4;
        }
        // Remainder
        while x < w {
            row.add(x).write(color);
            x += 1;
        }
    }
}
```

## 12.3 Cache-Friendly Render Order

```rust
// Naive: iterate widgets, each writes scattered pixels
// → poor cache behavior: cache misses on every pixel row

// Cache-friendly: scanline-ordered rendering
// → all writes to row N happen before row N+1

pub struct ScanlineRenderer {
    active_spans: BTreeMap<i32, Vec<Span>>,  // y → list of horizontal spans
}

impl ScanlineRenderer {
    pub fn add_fill_rect(&mut self, rect: Rect, color: Color) {
        for y in rect.y..rect.y + rect.h {
            self.active_spans.entry(y).or_default().push(Span {
                x0: rect.x, x1: rect.x + rect.w, color,
            });
        }
    }

    pub fn rasterize(&self, buf: &mut BackBuffer) {
        for (&y, spans) in &self.active_spans {
            for span in spans {
                buf.fill_scanline(y, span.x0, span.x1, span.color);
            }
        }
    }
}
```

## 12.4 Lock-Free Event Queue

```rust
// SPSC (Single Producer Single Consumer) ring buffer for event queue
// IRQ handler produces, main loop consumes — no mutex needed
pub struct SpscQueue<T, const N: usize> {
    storage: [MaybeUninit<T>; N],
    head:    AtomicUsize,   // consumer reads
    tail:    AtomicUsize,   // producer writes
}

impl<T: Copy, const N: usize> SpscQueue<T, N> {
    pub fn push(&self, val: T) -> bool {
        let tail = self.tail.load(Ordering::Relaxed);
        let next = (tail + 1) % N;
        if next == self.head.load(Ordering::Acquire) {
            return false; // full
        }
        unsafe { (*self.storage[tail].as_ptr() as *mut T).write(val) };
        self.tail.store(next, Ordering::Release);
        true
    }

    pub fn pop(&self) -> Option<T> {
        let head = self.head.load(Ordering::Relaxed);
        if head == self.tail.load(Ordering::Acquire) {
            return None; // empty
        }
        let val = unsafe { self.storage[head].assume_init_read() };
        self.head.store((head + 1) % N, Ordering::Release);
        Some(val)
    }
}
```

---

# 13. Complete Module Architecture

## 13.1 Module Dependency Graph

```
ankh_kernel (core kernel)
├── ankh_arch        (x86_64, UEFI, interrupts, paging)
├── ankh_alloc       (frame allocator, heap, arena, pools)
├── ankh_drivers
│   ├── ankh_ps2     (keyboard + mouse)
│   ├── ankh_usb     (xHCI, HID)
│   ├── ankh_virtio  (virtio-net, virtio-gpu)
│   └── ankh_pci     (PCI enumeration, BAR mapping)
│
ankh_display (graphics subsystem — depends on ankh_kernel)
├── ankh_framebuffer  (UEFI GOP, display init, WC mapping)
├── ankh_renderer     (draw commands, rasterizer, blending)
│   ├── ankh_color    (color types, blending, gamma)
│   ├── ankh_geometry (Rect, Point, Size, Transform)
│   └── ankh_simd     (SIMD accelerated fills, blends)
├── ankh_text         (fonts, glyph cache, text shaping)
│   ├── ankh_bitmap_font  (PSF2)
│   └── ankh_truetype     (TTF/OTF rasterizer, atlas)
├── ankh_animation    (timeline, springs, bezier, particles)
└── ankh_compositor   (double buffer, dirty regions, present)

ankh_ui (widget framework — depends on ankh_display)
├── ankh_layout       (flexbox solver, constraints)
├── ankh_widgets      (all widget implementations)
│   ├── primitives    (Button, Label, TextBox, Image)
│   ├── containers    (Panel, ScrollView, Split, Tabs)
│   ├── overlay       (Menu, Tooltip, Notification, Modal)
│   └── complex       (TerminalWidget, CodeEditor, FileTree)
├── ankh_theme        (colors, fonts, spacing, dark/light)
└── ankh_events       (event types, dispatch, focus, hit test)

ankh_wm (window manager — depends on ankh_ui)
├── ankh_windows      (Window, decorations, state)
├── ankh_compositor_wm (layer compositing, z-order)
├── ankh_effects      (blur, shadow, animations)
├── ankh_desktop      (desktop background, icons, dock)
└── ankh_workspaces   (virtual desktops, switching)

ankh_shell (shell application — depends on ankh_wm, ankh_ui)
├── ankh_line_editor  (readline equivalent)
├── ankh_completion   (autocomplete, fuzzy find)
├── ankh_history      (command history, search)
├── ankh_builtins     (cd, ls, ps, kill, etc.)
├── ankh_exec         (process creation, pipes)
└── ankh_highlighting (syntax highlighting for shell)

ankh_apps (user applications — depends on ankh_shell, ankh_ui)
├── terminal
├── file_manager
├── text_editor
└── settings
```

## 13.2 Kernel Integration Strategy

```rust
// main.rs — kernel entry point integrating graphics subsystem

#[no_mangle]
pub extern "C" fn kernel_main(boot_info: *const BootInfo) -> ! {
    // 1. Architecture init (GDT, IDT, paging)
    arch::init();

    // 2. Heap allocator
    heap::init(HEAP_START, HEAP_SIZE);

    // 3. Framebuffer (from UEFI boot info)
    let fb_info = unsafe { (*boot_info).framebuffer };
    let display = DisplayManager::init(fb_info);

    // 4. Input drivers
    let input = InputManager::init();
    keyboard::init(input.keyboard_queue());
    mouse::init(input.mouse_queue());

    // 5. Graphics subsystem
    let mut gfx = GraphicsSystem::new(display);

    // 6. Window manager
    let mut wm = WindowManager::new(gfx.compositor());

    // 7. Desktop
    let desktop = Desktop::new(&mut wm);
    desktop.launch_shell(&mut wm);

    // 8. Main loop
    loop {
        let frame_start = rdtsc();

        // Input
        while let Some(event) = input.poll() {
            wm.dispatch_event(event);
        }

        // Tick (animations, timers)
        let now = time::now_seconds();
        wm.tick(now);

        // Render
        wm.render(&mut gfx);
        gfx.present();

        // Frame pacing
        frame_pacer.wait_for_frame_budget(frame_start);
    }
}
```

---

# 14. Prior Art Analysis

## 14.1 SerenityOS

**Architecture:** Monolithic kernel, LibGUI retained-mode widget toolkit, Compositor daemon, WindowServer IPC.

**Strengths:**
- Complete, working desktop OS from scratch
- Clean C++ architecture with familiar UNIX semantics
- Excellent reference for what a small team can achieve
- Beautiful UI design for a hobby OS

**Weaknesses:**
- C++ — no memory safety
- IPC overhead between compositor and applications
- No `no_std` equivalent — requires full userspace

**Extract for ANKH:**
- The window decoration style and color palette
- The concept of a per-process painting surface composited by a central server
- LibCore's event loop design (adapted to Rust async)

## 14.2 Redox OS

**Architecture:** Microkernel, Orbital display server, OrbTK widget toolkit, scheme-based IPC.

**Strengths:**
- Pure Rust — most directly comparable to ANKH
- Microkernel design with capability-based security
- Working graphical desktop
- `no_std` drivers

**Weaknesses:**
- OrbTK is incomplete and slow to develop
- Orbital display server has limited compositor effects
- Performance not competitive with mainstream desktops
- Limited GPU acceleration

**Extract for ANKH:**
- Orbital's framebuffer scheme as a model for the display server interface
- How `no_std` Rust drivers are structured in a real project
- Scheme-based IPC as a future ANKH IPC model

## 14.3 Orbital (Redox)

The Orbital display server accepts window creation/resize/draw commands over a scheme. Each window gets a pixel buffer. The server composites all windows. Simple, but lacks effects.

**Extract:** The surface-per-window model is correct. ANKH uses this.

## 14.4 COSMIC Desktop (System76)

**Architecture:** Wayland compositor built in Rust using Smithay, COSMIC Toolkit (Iced-based).

**Strengths:**
- Production-quality Rust UI code
- Iced widget framework is well-designed
- GPU-accelerated via wgpu

**Weaknesses:**
- Requires Linux/Wayland
- Iced has a learning curve
- Depends on the entire Linux graphics stack

**Extract for ANKH:**
- Iced's message-passing architecture (The Elm Architecture)
- COSMIC's design language and color system
- How Rust async integrates with UI event loops

## 14.5 Windows DWM (Desktop Window Manager)

**Architecture:** Runs in a protected process, uses DirectComposition, every window renders to a DirectX surface, DWM composites with GPU.

**Strengths:**
- GPU-accelerated compositing since Vista
- Per-monitor DPI
- Smooth animations at 144Hz+
- Aero blur/transparency

**Weaknesses:**
- Closed source
- Monolithic process — crash = black screen
- Complex legacy API surface

**Extract for ANKH:**
- The layered window model (each window = surface, compositor blends)
- Per-monitor DPI handling strategy
- The concept of "live thumbnails" in the taskbar

## 14.6 Quartz Compositor (macOS)

**Architecture:** CoreGraphics for 2D rendering, Metal for GPU, WindowServer for compositing, each app has a CALayer tree that the compositor uses.

**Strengths:**
- Best-in-class animation system (Core Animation)
- Sub-pixel font rendering
- Unified API from UIKit to AppKit

**Weaknesses:**
- Closed source
- Tightly coupled to macOS kernel

**Extract for ANKH:**
- Core Animation's implicit animation model
- The CALayer concept: every visual element is a compositable layer
- Spring animation physics parameters

## 14.7 Android SurfaceFlinger

**Architecture:** Each app draws to a Surface (gralloc buffer), SurfaceFlinger composites using HWC (Hardware Compositor) or OpenGL.

**Strengths:**
- Works across wildly different hardware
- HWC offloads composition to display processor
- Triple buffering for smooth scrolling

**Extract for ANKH:**
- The HWC abstraction as a model for ANKH's future GPU compositor backend
- How Android handles the software-to-hardware compositor fallback (exactly what ANKH needs)

---

# 15. Crate Structure

```
ankh/
├── Cargo.toml                    # workspace
├── kernel/                       # ankh_kernel
│   ├── Cargo.toml
│   └── src/
│       ├── main.rs
│       ├── arch/                 # x86_64, UEFI, GDT/IDT
│       ├── mem/                  # paging, heap, frame alloc
│       ├── proc/                 # scheduler, tasks, syscalls
│       └── drivers/              # PCI, PS2, USB, VirtIO
│
├── display/                      # ankh_display
│   ├── Cargo.toml
│   └── src/
│       ├── lib.rs
│       ├── framebuffer.rs        # UEFI GOP, display init
│       ├── color.rs              # Color, blending, gamma
│       ├── geometry.rs           # Rect, Point, Transform
│       ├── buffer.rs             # BackBuffer, Surface
│       ├── renderer/
│       │   ├── mod.rs
│       │   ├── rasterizer.rs     # Software rasterizer
│       │   ├── simd.rs           # SIMD fills
│       │   ├── gradient.rs
│       │   └── shadow.rs
│       ├── text/
│       │   ├── mod.rs
│       │   ├── bitmap_font.rs    # PSF2
│       │   ├── truetype.rs       # TTF rasterizer
│       │   ├── atlas.rs          # Glyph atlas
│       │   └── shaper.rs         # Text shaping
│       ├── animation/
│       │   ├── mod.rs
│       │   ├── timeline.rs
│       │   ├── easing.rs
│       │   ├── spring.rs
│       │   └── particles.rs
│       └── compositor.rs         # Double buffering, dirty rects
│
├── ui/                           # ankh_ui
│   ├── Cargo.toml
│   └── src/
│       ├── lib.rs
│       ├── widget.rs             # Widget trait
│       ├── layout/
│       │   ├── flexbox.rs
│       │   └── grid.rs
│       ├── widgets/
│       │   ├── button.rs
│       │   ├── label.rs
│       │   ├── textbox.rs
│       │   ├── scrollview.rs
│       │   ├── panel.rs
│       │   ├── terminal.rs       # TerminalWidget, VT parser
│       │   ├── code_editor.rs
│       │   ├── menu.rs
│       │   ├── tabs.rs
│       │   └── ...
│       ├── theme.rs
│       └── events.rs
│
├── wm/                           # ankh_wm
│   ├── Cargo.toml
│   └── src/
│       ├── lib.rs
│       ├── window.rs
│       ├── compositor.rs
│       ├── focus.rs
│       ├── desktop.rs
│       └── workspaces.rs
│
└── shell/                        # ankh_shell
    ├── Cargo.toml
    └── src/
        ├── lib.rs
        ├── line_editor.rs
        ├── completion.rs
        ├── history.rs
        ├── builtins.rs
        └── executor.rs
```

### `no_std` Cargo.toml Template

```toml
[package]
name = "ankh_display"
version = "0.1.0"
edition = "2021"

[features]
default = ["avx2"]
avx2 = []
sse4 = []

[dependencies]
# no external dependencies for MVP — pure Rust no_std
# Future: add specific no_std crates as needed

[profile.release]
opt-level = 3
lto = true
codegen-units = 1
panic = "abort"

[lib]
crate-type = ["staticlib"]
```

---

# 16. Development Roadmap

## Phase 1: MVP Graphical Boot (4–6 weeks)

**Goal:** Boot to a graphical desktop with a working terminal.

```
Week 1: Framebuffer foundation
  ✓ UEFI GOP init, WC mapping
  ✓ BackBuffer allocation
  ✓ fill_rect, fill_rrect, draw_line primitives
  ✓ Basic alpha blending
  ✓ Double buffer + dirty rect present

Week 2: Text rendering
  ✓ PSF2 bitmap font loading
  ✓ ASCII text rendering
  ✓ Glyph cache
  ✓ Cursor rendering

Week 3: Widget foundation
  ✓ Widget trait
  ✓ Flex layout
  ✓ Panel, Label, Button
  ✓ Event dispatch + hit testing

Week 4: Terminal widget
  ✓ VT100/ANSI parser
  ✓ TerminalWidget rendering
  ✓ Keyboard input routing
  ✓ Scrollback

Week 5: Window manager
  ✓ Window struct + decorations
  ✓ Move + resize
  ✓ Focus management
  ✓ Basic compositor

Week 6: Shell integration
  ✓ Shell runs in TerminalWidget
  ✓ Input from GUI keyboard events
  ✓ Output to terminal renderer
  ✓ Boot to graphical shell
```

## Phase 2: UI Polish (6–8 weeks)

```
- Rounded corners, shadows, gradients
- Spring animations (window open/close/move)
- Smooth scrolling with momentum
- TrueType font loading + rasterization
- Glyph atlas + text shaping
- Frosted glass compositor effects
- Dark/light theme system
- Notification system
- Context menus, tooltips
- Tab management
- File manager widget
```

## Phase 3: Application Framework (8–12 weeks)

```
- Code editor with syntax highlighting
- File browser
- Settings application
- Markdown viewer
- Image viewer
- VirtIO GPU acceleration
- Multiple monitor support
- HiDPI / scaling
- Clipboard
- Drag and drop
```

## Phase 4: Production Hardening (Ongoing)

```
- Intel i915 GPU driver
- AMD AMDGPU driver
- Per-process page tables (memory isolation)
- GPU-accelerated compositor
- 120/144Hz display support
- Accessibility (screen reader, high contrast)
- Internationalization (Unicode BiDi, CJK, RTL)
- Audio subsystem
```

---

# 17. Risks & Scalability

## 17.1 Technical Risks

| Risk | Severity | Likelihood | Mitigation |
|---|---|---|---|
| Framebuffer pixel format mismatch (BGR vs RGB) | High | Medium | Auto-detect at boot, abstract behind pixel write function |
| SIMD crashes on unsupported CPU features | High | Low | Runtime CPUID check, fallback scalar path |
| Arena OOM during complex frames | High | Medium | Oversized arenas + utilization telemetry |
| Font atlas overflow | Medium | High | LRU eviction policy, atlas size monitoring |
| Stack overflow in recursive widget layout | High | Low | Iterative layout algorithm, no recursion |
| Timer precision for 60Hz frame pacing | Medium | Medium | HPET fallback to APIC, RDTSC calibration |
| TrueType rasterizer correctness | High | High | Validate against known reference bitmaps |
| `no_std` + `alloc` panics | High | Medium | Custom panic handler, global OOM handler |

## 17.2 Performance Scalability

```
Resolution Scaling:
  1080p: ~8MB back buffer,  ~16ms raster time (manageable)
  1440p: ~15MB back buffer, ~28ms raster time (needs SIMD optimization)
  4K:    ~33MB back buffer, ~60ms raster time (requires GPU)

Widget Count Scaling:
  < 100 widgets:  no issues
  100-500 widgets: dirty rect system critical
  > 500 widgets:  virtual list required (only render visible items)

Font Scaling:
  < 20 font sizes: atlas fits in 2048×2048
  > 20 font sizes: need atlas eviction or multiple atlases

Window Count Scaling:
  < 10 windows:   simple round-robin composition
  > 10 windows:   need spatial indexing for hit testing and dirty rects
```

## 17.3 Architecture Scalability

The layered architecture (`kernel → display → ui → wm → shell → apps`) enforces a strict dependency hierarchy. This prevents circular dependencies and ensures each layer can be tested independently.

The primary scalability concern is the transition from a single-process kernel model to a multi-process model with inter-process rendering:

```
Phase 1-2 (current): All rendering in kernel space
  Pro: Simple, no IPC overhead, direct framebuffer access
  Con: App crash = kernel crash

Phase 3-4 (future): Process-isolated rendering
  Each app renders to its own surface (userspace memory)
  Window Manager compositor runs in a privileged process
  Surfaces shared to compositor via shared memory descriptors
  Pro: Fault isolation, security
  Con: IPC overhead, shared memory mapping complexity
```

The key architectural decision is to design `ankh_display` and `ankh_ui` as libraries that work in *both* kernel space and userspace. Since they're `no_std`, this is achievable — the only kernel dependency is the allocator and framebuffer pointer, both of which can be injected via trait objects.

```rust
// Designed for both kernel and future userspace use:
pub trait GraphicsBackend {
    fn present(&mut self, dirty: &DirtyRegion, buffer: &BackBuffer);
    fn dimensions(&self) -> (u32, u32);
}

// Kernel implementation: writes directly to framebuffer
pub struct FramebufferBackend { fb: Framebuffer }

// Future userspace implementation: sends surface to WM via IPC
pub struct IpcSurfaceBackend { window_id: u32, ipc: IpcChannel }
```

---

# Appendix: Key Data Structure Summary

```
Color:           (r: u8, g: u8, b: u8, a: u8) — 32 bits, sRGB + alpha
Point:           (x: i32, y: i32) — screen coordinates
Rect:            (x: i32, y: i32, w: i32, h: i32)
Transform:       3×3 affine matrix (f32)
GlyphKey:        (font_id: u16, size_px: u16, glyph_id: u32)
AtlasEntry:      (uv_rect: Rect, offset: Point, advance: f32)
TaskContext:     (rsp: u64, cr3: u64, fxsave: [u8; 512])
BackBuffer:      (*mut u32, width: u32, height: u32, stride: u32)
Surface:         BackBuffer + dirty: DirtyRegion
Layer:           (surface: Surface, rect: Rect, opacity: f32, z: u32)
WindowId:        u32
WidgetId:        u64 (high bits = window, low bits = local id)
AnimTrackId:     u32
```

---

This document defines the complete technical architecture for ANKH's graphical subsystem. It is intentionally implementation-agnostic at the API boundary level: each module specifies its interface contract without over-specifying internal algorithms, giving implementation flexibility while maintaining correctness guarantees at the boundary. The roadmap is staged so that every phase produces a usable, demonstrable system rather than requiring the entire stack to land simultaneously.