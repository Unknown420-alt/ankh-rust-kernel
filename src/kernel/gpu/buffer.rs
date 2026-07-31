//! Buffer — 2D character cell grid with FrankenTUI-inspired architecture
//!
//! 16-byte Cell model (cache-aligned), dirty-span interval tracking per row,
//! zero-alloc diffing, and Porter-Duff alpha compositing.
//!
//! Render cycle: Widgets → Buffer → Diff → Flush to VGA framebuffer.

use crate::kernel::gpu::color::Color;

/// Cell attributes bitflags
pub const ATTR_BOLD: u16 = 0x0001;
pub const ATTR_DIM: u16 = 0x0002;
pub const ATTR_UNDERLINE: u16 = 0x0004;
pub const ATTR_REVERSE: u16 = 0x0008;

/// A single 16-byte character cell (FrankenTUI-inspired model).
/// Layout: ch(1) + pad(1) + fg(4) + bg(4) + attrs(2) + generation(2) + pad(2) = 16 bytes
#[repr(C)]
#[derive(Clone, Copy)]
pub struct Cell {
    pub ch: u8,
    _pad: u8,
    pub fg: Color,
    pub bg: Color,
    pub attrs: u16,
    pub generation: u16,
}

impl Cell {
    pub const SPACE: Cell = Cell {
        ch: b' ', _pad: 0,
        fg: Color::rgb(200, 200, 200), bg: Color::rgb(17, 17, 17),
        attrs: 0, generation: 0,
    };

    #[inline]
    pub fn new(ch: u8, fg: Color, bg: Color) -> Self {
        Cell { ch, _pad: 0, fg, bg, attrs: 0, generation: 0 }
    }

    #[inline]
    pub fn styled(ch: u8, fg: Color, bg: Color, attrs: u16) -> Self {
        Cell { ch, _pad: 0, fg, bg, attrs, generation: 0 }
    }

    /// Pixel-perfect equality (for diff — skip generation)
    #[inline]
    pub fn content_eq(&self, other: &Cell) -> bool {
        self.ch == other.ch && self.fg == other.fg && self.bg == other.bg && self.attrs == other.attrs
    }
}

/// Dirty span: interval of changed cells in a row [start, end)
#[derive(Clone, Copy)]
pub struct DirtySpan {
    pub start: u16,
    pub end: u16,
}

/// 2D cell buffer with per-row dirty-span tracking.
/// Widgets render here; flush() emits only changed cells to the VGA framebuffer.
pub struct Buffer {
    pub width: usize,
    pub height: usize,
    pub cells: [Cell; 80 * 30],
    pub prev: [Cell; 80 * 30],
    pub dirty_rows: [u8; 30],
    pub dirty_spans: [[DirtySpan; 16]; 30],
    pub dirty_counts: [u8; 30],
    pub generation: u16,
}

impl Buffer {
    pub fn new(width: usize, height: usize) -> Self {
        let cell = Cell::SPACE;
        Buffer {
            width: width.min(80),
            height: height.min(30),
            cells: [cell; 80 * 30],
            prev: [Cell::SPACE; 80 * 30],
            dirty_rows: [0xFF; 30], // all dirty initially
            dirty_spans: [[DirtySpan { start: 0, end: 0 }; 16]; 30],
            dirty_counts: [0; 30],
            generation: 0,
        }
    }

    #[inline]
    fn idx(&self, x: usize, y: usize) -> usize { y * self.width + x }

    #[inline]
    pub fn set_cell(&mut self, x: usize, y: usize, cell: Cell) {
        if x < self.width && y < self.height {
            let i = self.idx(x, y);
            if !self.cells[i].content_eq(&cell) {
                self.cells[i] = cell;
                self.mark_cell_dirty(x, y);
            }
        }
    }

    /// Get a reference to a cell (read-only).
    #[inline]
    pub fn get_cell(&self, x: usize, y: usize) -> Cell {
        if x < self.width && y < self.height {
            self.cells[self.idx(x, y)]
        } else {
            Cell::SPACE
        }
    }

    #[inline]
    pub fn set_str(&mut self, x: usize, y: usize, s: &str, fg: Color, bg: Color) {
        for (i, &ch) in s.as_bytes().iter().enumerate() {
            self.set_cell(x + i, y, Cell::new(ch, fg, bg));
        }
    }

    pub fn fill(&mut self, ch: u8, fg: Color, bg: Color) {
        let c = Cell::new(ch, fg, bg);
        for y in 0..self.height {
            for x in 0..self.width {
                let i = self.idx(x, y);
                if !self.cells[i].content_eq(&c) {
                    self.cells[i] = c;
                    self.mark_cell_dirty(x, y);
                }
            }
        }
    }

    pub fn fill_rect(&mut self, x: usize, y: usize, w: usize, h: usize, ch: u8, fg: Color, bg: Color) {
        let c = Cell::new(ch, fg, bg);
        for dy in 0..h {
            let row = y + dy;
            if row >= self.height { break; }
            for dx in 0..w {
                let col = x + dx;
                if col < self.width {
                    let i = self.idx(col, row);
                    if !self.cells[i].content_eq(&c) {
                        self.cells[i] = c;
                        self.mark_cell_dirty(col, row);
                    }
                }
            }
        }
    }

    pub fn clear(&mut self) {
        self.fill(b' ', Color::rgb(200, 200, 200), Color::rgb(17, 17, 17));
    }

    /// Porter-Duff alpha compositing: blend source cell over destination.
    /// C_out = C_src * α + C_dst * (1 - α)
    pub fn composite_cell(&mut self, x: usize, y: usize, ch: u8, fg: Color, alpha: u8) {
        if x >= self.width || y >= self.height { return; }
        let i = self.idx(x, y);
        let dst = self.cells[i];
        let blended = Color::rgb(
            blend(dst.fg.r, fg.r, alpha),
            blend(dst.fg.g, fg.g, alpha),
            blend(dst.fg.b, fg.b, alpha),
        );
        self.cells[i] = Cell::new(ch, blended, dst.bg);
        self.mark_cell_dirty(x, y);
    }

    /// Flush the entire buffer to VGA framebuffer (ignoring dirty tracking).
    pub fn flush_full(&mut self) {
        self.generation = self.generation.wrapping_add(1);

        let fb = unsafe { crate::kernel::gpu::display::FB_BASE };
        let stride = unsafe { crate::kernel::gpu::display::FB_STRIDE } as usize;
        let bpp = unsafe { crate::kernel::gpu::display::FB_BPP } as usize;

        // VGA text mode path (bpp=2, stride=160, fb=0xB8000)
        if bpp == 2 && fb >= 0xB8000 && fb < 0xC0000 {
            for row in 0..self.height.min(25) {
                for col in 0..self.width.min(80) {
                    let i = self.idx(col, row);
                    let cell = self.cells[i];
                    let offset = (row * 80 + col) * 2;
                    unsafe {
                        core::ptr::write_volatile((fb + offset) as *mut u8, cell.ch);
                        let attr = (rgb_to_vga3(cell.bg) << 4) | rgb_to_vga3(cell.fg);
                        core::ptr::write_volatile((fb + offset + 1) as *mut u8, attr);
                    }
                    self.prev[i] = cell;
                }
            }
            return;
        }

        // Pixel framebuffer path (VESA/etc)
        let fb_w = unsafe { crate::kernel::gpu::display::FB_WIDTH };
        let fb_h = unsafe { crate::kernel::gpu::display::FB_HEIGHT };
        if fb != 0 && stride != 0 && bpp >= 3 {
            let bg = self.cells[0].bg;
            for y in 0..fb_h as usize {
                for x in 0..fb_w as usize {
                    let off = y * stride + x * bpp;
                    unsafe {
                        let p = (fb + off) as *mut u8;
                        core::ptr::write_volatile(p, bg.b);
                        core::ptr::write_volatile(p.add(1), bg.g);
                        core::ptr::write_volatile(p.add(2), bg.r);
                        if bpp >= 4 { core::ptr::write_volatile(p.add(3), 0xFF); }
                    }
                }
            }
        }

        // Mark all rows dirty
        for i in 0..self.height {
            self.dirty_rows[i] = 0xFF;
            self.dirty_spans[i][0] = DirtySpan { start: 0, end: self.width as u16 };
            self.dirty_counts[i] = 1;
        }
        self.flush();
    }

    /// Flush only dirty cells to the VGA framebuffer.
    /// Uses dirty-span tracking to skip unchanged rows entirely.
    pub fn flush(&mut self) {
        let fb = unsafe { crate::kernel::gpu::display::FB_BASE };
        let stride = unsafe { crate::kernel::gpu::display::FB_STRIDE } as usize;
        let bpp = unsafe { crate::kernel::gpu::display::FB_BPP } as usize;
        if fb == 0 || stride == 0 || bpp == 0 { return; }

        // VGA text mode path
        if bpp == 2 && fb >= 0xB8000 && fb < 0xC0000 {
            for row in 0..self.height.min(25) {
                if self.dirty_rows[row] == 0 { continue; }
                for col in 0..self.width.min(80) {
                    let i = self.idx(col, row);
                    let cell = self.cells[i];
                    if cell.content_eq(&self.prev[i]) { continue; }
                    let offset = (row * 80 + col) * 2;
                    unsafe {
                        core::ptr::write_volatile((fb + offset) as *mut u8, cell.ch);
                        let attr = (rgb_to_vga3(cell.bg) << 4) | rgb_to_vga3(cell.fg);
                        core::ptr::write_volatile((fb + offset + 1) as *mut u8, attr);
                    }
                    self.prev[i] = cell;
                }
                self.dirty_rows[row] = 0;
                self.dirty_counts[row] = 0;
            }
            return;
        }

        use crate::kernel::gpu::font;

        self.generation = self.generation.wrapping_add(1);

        for row in 0..self.height {
            // Skip rows with no dirty spans
            if self.dirty_rows[row] == 0 { continue; }
            if self.dirty_counts[row] == 0 { continue; }

            let span_count = self.dirty_counts[row] as usize;
            for si in 0..span_count {
                let span = self.dirty_spans[row][si];
                let start = span.start as usize;
                let end = span.end as usize;

                for col in start..end {
                    if col >= self.width { break; }
                    let i = self.idx(col, row);
                    let cell = self.cells[i];

                    // Skip unchanged cells
                    if cell.content_eq(&self.prev[i]) { continue; }

                    let px_x = col * 8;
                    let py_y = row * 16;

                    let fb_w = unsafe { crate::kernel::gpu::display::FB_WIDTH } as usize;
                    let fb_h = unsafe { crate::kernel::gpu::display::FB_HEIGHT } as usize;
                    let fb_size = fb_h * stride;

                    // Background fill
                    for dy in 0..16usize {
                        let abs_y = py_y + dy;
                        if abs_y >= fb_h { continue; }
                        for dx in 0..8usize {
                            let abs_x = px_x + dx;
                            if abs_x >= fb_w { continue; }
                            let off = abs_y * stride + abs_x * bpp;
                            if off + bpp > fb_size { continue; }
                            unsafe {
                                let p = (fb + off) as *mut u8;
                                core::ptr::write_volatile(p, cell.bg.b);
                                core::ptr::write_volatile(p.add(1), cell.bg.g);
                                core::ptr::write_volatile(p.add(2), cell.bg.r);
                                if bpp >= 4 { core::ptr::write_volatile(p.add(3), 0xFF); }
                            }
                        }
                    }

                    // Glyph
                    if cell.ch != b' ' {
                        let glyph = &font::FONT_8X16[(cell.ch as usize) & 127];
                        for gy in 0..16usize {
                            let abs_y = py_y + gy;
                            if abs_y >= fb_h { continue; }
                            let bits = glyph[gy];
                            if bits == 0 { continue; }
                            for bit in 0..8usize {
                                if bits & (0x80 >> bit) != 0 {
                                    let abs_x = px_x + bit;
                                    if abs_x >= fb_w { continue; }
                                    let off = abs_y * stride + abs_x * bpp;
                                    if off + bpp > fb_size { continue; }
                                    unsafe {
                                        let p = (fb + off) as *mut u8;
                                        core::ptr::write_volatile(p, cell.fg.b);
                                        core::ptr::write_volatile(p.add(1), cell.fg.g);
                                        core::ptr::write_volatile(p.add(2), cell.fg.r);
                                    }
                                }
                            }
                        }
                    }

                    self.prev[i] = cell;
                }
            }
            self.dirty_rows[row] = 0;
            self.dirty_counts[row] = 0;
        }
    }

    /// Mark a single cell dirty — extends or creates a dirty span for its row.
    #[inline]
    fn mark_cell_dirty(&mut self, x: usize, y: usize) {
        if y >= self.height { return; }
        self.dirty_rows[y] = 1;

        // Try to merge into existing span
        let count = self.dirty_counts[y] as usize;
        for si in 0..count {
            let span = &mut self.dirty_spans[y][si];
            // Extend if adjacent or overlapping
            if x >= span.start as usize - 1 && x <= span.end as usize + 1 {
                span.start = span.start.min(x as u16);
                span.end = span.end.max((x + 1) as u16);
                return;
            }
        }
        // New span
        if count < 16 {
            self.dirty_spans[y][count] = DirtySpan { start: x as u16, end: (x + 1) as u16 };
            self.dirty_counts[y] += 1;
        }
    }
}

/// Porter-Duff alpha blend: `dst * (1 - a) + src * a`
#[inline]
fn blend(dst: u8, src: u8, alpha: u8) -> u8 {
    let d = dst as u16;
    let s = src as u16;
    let a = alpha as u16;
    ((d * (256 - a) + s * a) / 256) as u8
}

/// Map RGB color to nearest VGA 16-color palette index (3-bit: R|G<<1|B<<2)
#[inline]
fn rgb_to_vga3(c: crate::kernel::gpu::color::Color) -> u8 {
    let r = if c.r > 85 { 1 } else { 0 };
    let g = if c.g > 85 { 1 } else { 0 };
    let b = if c.b > 85 { 1 } else { 0 };
    r | (g << 1) | (b << 2)
}
