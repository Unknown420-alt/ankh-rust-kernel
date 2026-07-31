//! Geometry — Rect, Layout, and constraint-based splitting.
//!
//! Pure value types. No heap, no allocator.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rect {
    pub x: u16,
    pub y: u16,
    pub width: u16,
    pub height: u16,
}

impl Rect {
    pub const fn new(x: u16, y: u16, width: u16, height: u16) -> Self {
        Rect { x, y, width, height }
    }

    pub const fn contains(&self, px: u16, py: u16) -> bool {
        px >= self.x && px < self.x.saturating_add(self.width)
            && py >= self.y && py < self.y.saturating_add(self.height)
    }

    pub const fn area(&self) -> u32 {
        self.width as u32 * self.height as u32
    }

    /// Shrink by 1 on each side (for inner content area).
    pub const fn inner(&self) -> Self {
        Rect {
            x: self.x.saturating_add(1),
            y: self.y.saturating_add(1),
            width: self.width.saturating_sub(2),
            height: self.height.saturating_sub(2),
        }
    }

    /// Shrink by custom amounts.
    pub const fn padding(&self, top: u16, bottom: u16, left: u16, right: u16) -> Self {
        Rect {
            x: self.x.saturating_add(left),
            y: self.y.saturating_add(top),
            width: self.width.saturating_sub(left.saturating_add(right)),
            height: self.height.saturating_sub(top.saturating_add(bottom)),
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub enum Constraint {
    Length(u16),
    Percentage(u8),
    Min(u16),
    Max(u16),
}

pub struct Layout {
    constraints: [Constraint; 8],
    count: usize,
    direction: Direction,
}

#[derive(Clone, Copy, Debug)]
enum Direction {
    Horizontal,
    Vertical,
}

impl Layout {
    pub fn vertical() -> Self {
        Layout {
            constraints: [Constraint::Length(0); 8],
            count: 0,
            direction: Direction::Vertical,
        }
    }

    pub fn horizontal() -> Self {
        Layout {
            constraints: [Constraint::Length(0); 8],
            count: 0,
            direction: Direction::Horizontal,
        }
    }

    pub fn constraints(mut self, c: &[Constraint]) -> Self {
        self.count = c.len().min(8);
        for i in 0..self.count {
            self.constraints[i] = c[i];
        }
        self
    }

    /// Split a Rect into sub-areas based on constraints.
    pub fn split(&self, area: Rect) -> [Rect; 8] {
        let mut result = [Rect::new(0, 0, 0, 0); 8];

        let total = match self.direction {
            Direction::Vertical => area.height,
            Direction::Horizontal => area.width,
        };

        // First pass: compute fixed total
        let mut fixed: u16 = 0;
        let mut flexible: u16 = 0;
        for i in 0..self.count {
            match self.constraints[i] {
                Constraint::Length(n) => fixed = fixed.saturating_add(n),
                Constraint::Min(n) => {
                    fixed = fixed.saturating_add(n);
                    flexible += 1;
                }
                _ => flexible += 1,
            }
        }

        let remaining = total.saturating_sub(fixed);
        let per_flex = if flexible > 0 { remaining / flexible } else { 0 };

        let mut offset: u16 = 0;
        for i in 0..self.count {
            let size = match self.constraints[i] {
                Constraint::Length(n) => n.min(total.saturating_sub(offset)),
                Constraint::Percentage(p) => {
                    let v = (total as u32 * p as u32 / 100) as u16;
                    v.max(1).min(total.saturating_sub(offset))
                }
                Constraint::Min(n) => per_flex.max(n).min(total.saturating_sub(offset)),
                Constraint::Max(n) => per_flex.min(n).min(total.saturating_sub(offset)),
            };

            result[i] = match self.direction {
                Direction::Vertical => {
                    Rect::new(area.x, area.y + offset, area.width, size)
                }
                Direction::Horizontal => {
                    Rect::new(area.x + offset, area.y, size, area.height)
                }
            };
            offset = offset.saturating_add(size);
        }

        result
    }
}
