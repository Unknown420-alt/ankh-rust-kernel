//! Layout — constraint-based area splitting (Ratatui-inspired)
//!
//! Splits a Rect into sub-areas using Length, Percentage, Min, Max constraints.

/// A rectangle defined by (x, y, width, height)
#[derive(Clone, Copy)]
pub struct Rect {
    pub x: usize,
    pub y: usize,
    pub w: usize,
    pub h: usize,
}

impl Rect {
    pub const fn new(x: usize, y: usize, w: usize, h: usize) -> Self {
        Rect { x, y, w, h }
    }

    pub fn contains(&self, px: usize, py: usize) -> bool {
        px >= self.x && px < self.x + self.w && py >= self.y && py < self.y + self.h
    }
}

/// How to split an area
#[derive(Clone, Copy)]
pub enum Direction {
    Horizontal,
    Vertical,
}

/// A sizing constraint for layout splitting
#[derive(Clone, Copy)]
pub enum Constraint {
    /// Fixed number of cells
    Length(u16),
    /// Percentage of parent
    Percentage(u16),
    /// Minimum size
    Min(u16),
    /// Maximum size
    Max(u16),
}

/// Split a Rect into sub-areas based on constraints
pub fn split(area: Rect, dir: Direction, constraints: &[Constraint]) -> [Rect; 8] {
    let mut result = [Rect::new(0, 0, 0, 0); 8];
    let count = constraints.len().min(8);

    // First pass: calculate total fixed/known sizes
    let total = match dir {
        Direction::Vertical => area.h,
        Direction::Horizontal => area.w,
    };

    let mut fixed_total: usize = 0;
    let mut flexible_count: usize = 0;
    for c in constraints {
        match c {
            Constraint::Length(n) => fixed_total += *n as usize,
            Constraint::Percentage(_) => flexible_count += 1,
            Constraint::Min(n) => { fixed_total += *n as usize; flexible_count += 1; }
            Constraint::Max(_) => flexible_count += 1,
        }
    }

    let remaining = total.saturating_sub(fixed_total);
    let per_flexible = if flexible_count > 0 { remaining / flexible_count } else { 0 };

    let mut offset: usize = 0;
    for (i, c) in constraints.iter().enumerate() {
        if i >= 8 { break; }
        let size = match c {
            Constraint::Length(n) => *n as usize,
            Constraint::Percentage(p) => {
                let base = total * (*p as usize) / 100;
                base.max(1)
            }
            Constraint::Min(n) => {
                let base = per_flexible;
                if base < *n as usize { *n as usize } else { base }
            }
            Constraint::Max(n) => {
                let base = per_flexible;
                if base > *n as usize { *n as usize } else { base }
            }
        };

        result[i] = match dir {
            Direction::Vertical => Rect::new(area.x, area.y + offset, area.w, size),
            Direction::Horizontal => Rect::new(area.x + offset, area.y, size, area.h),
        };
        offset += size;
    }

    result
}

/// Create a centered Rect within a parent
pub fn centered(parent: Rect, w: usize, h: usize) -> Rect {
    let x = parent.x + (parent.w.saturating_sub(w)) / 2;
    let y = parent.y + (parent.h.saturating_sub(h)) / 2;
    Rect::new(x, y, w, h)
}

/// Create a Rect with padding
pub fn padded(area: Rect, top: usize, bottom: usize, left: usize, right: usize) -> Rect {
    Rect::new(
        area.x + left,
        area.y + top,
        area.w.saturating_sub(left + right),
        area.h.saturating_sub(top + bottom),
    )
}
