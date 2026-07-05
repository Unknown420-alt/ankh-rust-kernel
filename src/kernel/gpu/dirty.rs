//! Dirty rectangle tracker for incremental rendering

use super::draw::Rect;

/// Tracks which regions of the framebuffer have changed since last present.
pub struct DirtyTracker {
    regions: [DirtyRegion; 256],
    count: usize,
}

#[derive(Clone, Copy)]
struct DirtyRegion {
    x: i32,
    y: i32,
    w: i32,
    h: i32,
}

impl DirtyTracker {
    pub const fn new() -> Self {
        DirtyTracker {
            regions: [DirtyRegion { x: 0, y: 0, w: 0, h: 0 }; 256],
            count: 0,
        }
    }

    /// Mark a rectangular region as dirty.
    pub fn mark(&mut self, x: i32, y: i32, w: i32, h: i32) {
        if w <= 0 || h <= 0 { return; }

        // Try to merge with existing region
        for i in 0..self.count {
            let r = &mut self.regions[i];
            if r.x <= x + w && r.x + r.w >= x && r.y <= y + h && r.y + r.h >= y {
                // Merge: expand to bounding box
                let nx = r.x.min(x);
                let ny = r.y.min(y);
                r.w = (r.x + r.w).max(x + w) - nx;
                r.h = (r.y + r.h).max(y + h) - ny;
                r.x = nx;
                r.y = ny;
                return;
            }
        }

        // No merge possible — add new region
        if self.count < 256 {
            self.regions[self.count] = DirtyRegion { x, y, w, h };
            self.count += 1;
        } else {
            // Overflow — mark entire screen dirty
            self.regions[0] = DirtyRegion { x: 0, y: 0, w: 9999, h: 9999 };
        }
    }

    /// Drain all dirty regions and reset.
    pub fn drain(&mut self, out: &mut [Rect]) -> usize {
        let n = self.count.min(out.len());
        for i in 0..n {
            let r = &self.regions[i];
            out[i] = Rect::new(r.x as f32, r.y as f32, r.w as f32, r.h as f32);
        }
        self.count = 0;
        n
    }

    pub fn is_empty(&self) -> bool {
        self.count == 0
    }

    pub fn clear(&mut self) {
        self.count = 0;
    }
}
