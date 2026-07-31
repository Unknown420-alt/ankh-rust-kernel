//! TUI — Terminal User Interface framework for ANKH kernel.
//!
//! Ratatui-inspired, stack-safe, no-allocator design.
//! All rendering uses &mut references. No struct is Copy except Style and small types.

pub mod geometry;
pub mod theme;
pub mod buffer;
pub mod widgets;
