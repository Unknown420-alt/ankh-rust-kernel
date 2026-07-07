//! ANKH Graphics Module
//!
//! Software framebuffer renderer with color primitives, rectangle fill,
//! alpha blending, dirty-rect tracking, and display initialization.

pub mod color;
pub mod framebuffer;
pub mod draw;
pub mod dirty;
pub mod display;
pub mod double_buffer;
pub mod compositor;
pub mod window;
pub mod widget;
pub mod desktop;
pub mod terminal;
pub mod shell_app;
pub mod font;
pub mod vesa;
pub mod theme;
pub mod buffer;
pub mod layout;
pub mod widget_block;
pub mod widget_paragraph;
pub mod widget_table;
