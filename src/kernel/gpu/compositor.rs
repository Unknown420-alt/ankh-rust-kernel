//! Compositor — renders z-ordered layers to the double buffer
//!
//! Each layer has a color, z-order, and visibility flag. The compositor
//! renders visible layers back-to-front into the double buffer, then
//! presents dirty regions to the display.

use super::color::Color;
use super::double_buffer::DoubleBuffer;
use super::draw::Rect;

const MAX_LAYERS: usize = 64;

/// A single compositable layer.
#[derive(Clone, Copy)]
pub struct Layer {
    pub id: u32,
    pub z_order: i32,
    pub visible: bool,
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
    pub fill: Color,
    pub border: Option<Color>,
    pub corner_radius: f32,
}

/// The compositor manages layers and renders them to a double buffer.
pub struct Compositor {
    layers: [LayerEntry; MAX_LAYERS],
    count: usize,
    needs_redraw: bool,
}

#[derive(Clone, Copy)]
struct LayerEntry {
    layer: Layer,
    dirty: bool,
}

/// Global z-order counter for auto-assigning unique z values.
static mut NEXT_Z: i32 = 0;

impl Layer {
    pub fn solid(id: u32, z: i32, x: f32, y: f32, w: f32, h: f32, fill: Color) -> Self {
        Layer { id, z_order: z, visible: true, x, y, w, h, fill, border: None, corner_radius: 0.0 }
    }
}

impl Compositor {
    pub const fn new() -> Self {
        Compositor {
            layers: [LayerEntry { layer: Layer { id: 0, z_order: 0, visible: false, x: 0.0, y: 0.0, w: 0.0, h: 0.0, fill: Color::BLACK, border: None, corner_radius: 0.0 }, dirty: false }; MAX_LAYERS],
            count: 0,
            needs_redraw: true,
        }
    }

    /// Add a layer. Returns its index.
    /// If layer.z_order is 0, auto-assigns a unique increasing z to prevent z-collisions.
    pub fn add_layer(&mut self, layer: Layer) -> usize {
        if self.count >= MAX_LAYERS { return MAX_LAYERS; }
        let mut l = layer;
        // H3: Auto-assign unique z when z==0 to prevent insertion-sort instability.
        // Two layers with the same z_order will flip ordering on every sort.
        if l.z_order == 0 {
            let next = unsafe { NEXT_Z };
            unsafe { NEXT_Z = next.wrapping_add(1); }
            l.z_order = next;
        }
        let idx = self.count;
        self.layers[idx] = LayerEntry { layer: l, dirty: true };
        self.count += 1;
        self.needs_redraw = true;
        idx
    }

    /// Get a mutable reference to a layer by index.
    pub fn layer_mut(&mut self, idx: usize) -> Option<&mut Layer> {
        self.layers.get_mut(idx).map(|e| &mut e.layer)
    }

    /// Mark a layer as dirty (needs re-render).
    pub fn mark_dirty(&mut self, idx: usize) {
        if idx < self.count {
            self.layers[idx].dirty = true;
            self.needs_redraw = true;
        }
    }

    /// H51: Set layer visibility (used when closing windows to remove their compositor layer).
    pub fn set_layer_visible(&mut self, idx: usize, visible: bool) {
        if idx < MAX_LAYERS {
            self.layers[idx].layer.visible = visible;
            self.layers[idx].dirty = true;
            self.needs_redraw = true;
        }
    }

    /// Render all visible layers to the double buffer's back buffer.
    /// NOTE: In VGA text mode (VBE disabled), the compositor's pixel output
    /// is not visible. Only call this when VBE/graphics mode is active.
    pub fn composite(&mut self, db: &mut DoubleBuffer) {
        if !self.needs_redraw { return; }
        // H10: Skip compositing in VGA text mode — pixel framebuffer not visible.
        // The VGA struct's `active` flag is only set when VBE mode is confirmed.
        if unsafe { !super::vesa::VGA.active } {
            self.needs_redraw = false;
            return;
        }
        self.needs_redraw = false;

        // Sort indices by z-order (simple insertion sort for small N)
        let mut order = [0usize; MAX_LAYERS];
        let mut n = 0;
        for i in 0..self.count {
            if self.layers[i].layer.visible {
                order[n] = i;
                n += 1;
            }
        }
        // Insertion sort by z_order
        for i in 1..n {
            let mut j = i;
            while j > 0 && self.layers[order[j - 1]].layer.z_order > self.layers[order[j]].layer.z_order {
                order.swap(j - 1, j);
                j -= 1;
            }
        }

        let mut bb = db.back_buffer();

        // Render each layer
        for i in 0..n {
            let idx = order[i];
            let l = &self.layers[idx].layer;
            super::draw::fill_rounded_rect(
                &mut bb, l.x, l.y, l.w, l.h, l.corner_radius, l.fill,
            );
            if let Some(border_color) = l.border {
                super::draw::stroke_rect(&mut bb, l.x, l.y, l.w, l.h, border_color);
            }
            self.layers[idx].dirty = false;
        }

        // Mark full screen dirty for present
        db.mark_full();
    }
}
