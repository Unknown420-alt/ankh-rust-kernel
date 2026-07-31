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
pub mod editor;
pub mod explorer;
pub mod panels;
pub mod ai_chat;
pub mod settings;
pub mod git_ui;
pub mod agent_ui;
pub mod ui_layout;
pub mod minishell;
pub mod widgets;
pub mod animation;
pub mod window_manager;
pub mod surface;
pub mod line_editor;
pub mod starfield;
pub mod completer;