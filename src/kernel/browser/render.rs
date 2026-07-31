//! Browser Renderer — renders DOM tree to framebuffer

use super::html::{DomTree, NodeType};
use crate::kernel::gpu::color::Color;
use crate::kernel::gpu::framebuffer::Framebuffer;

// Catppuccin Mocha colors for browser
const BG: Color = Color::rgb(30, 30, 46);       // #1E1E2E
const TEXT: Color = Color::rgb(205, 214, 244);   // #CDD6F4
const LINK: Color = Color::rgb(137, 180, 250);   // #89B4FA
const HEADING: Color = Color::rgb(203, 166, 247); // #CBA6F7
const BORDER: Color = Color::rgb(69, 71, 90);    // #45475A
const SURFACE: Color = Color::rgb(49, 50, 68);    // #313244

/// Render the DOM tree to the framebuffer
pub fn render_dom(
    fb: &mut Framebuffer,
    dom: &DomTree,
    scroll_y: i32,
    url_bar_h: u32,
) {
    let gw = 8u32;
    let gh = 16u32;

    // Clear background
    fb.fill_rect(0, 0, fb.width, fb.height, BG);

    // URL bar
    fb.fill_rect(0, 0, fb.width, url_bar_h, SURFACE);
    let url_text = "ankh://browser";
    render_text(fb, 8, 4, url_text, TEXT, gw, gh);

    // Content area
    let content_y = url_bar_h + 4;
    let mut cursor_y = content_y as i32 - scroll_y;
    let margin = 16u32;

    // Render DOM tree recursively
    render_node(fb, dom, 0, margin, &mut cursor_y, gw, gh, fb.width - margin * 2);
}

/// Render a DOM node and its children
fn render_node(
    fb: &mut Framebuffer,
    dom: &DomTree,
    node_idx: usize,
    x: u32,
    y: &mut i32,
    gw: u32,
    gh: u32,
    max_width: u32,
) {
    let node = &dom.nodes[node_idx];

    match node.node_type {
        NodeType::Text => {
            if *y >= 0 && *y < 480 {
                let text = core::str::from_utf8(&node.text[..node.text_len]).unwrap_or("");
                render_text(fb, x, *y as u32, text, TEXT, gw, gh);
            }
            *y += gh as i32 + 4; // Line spacing
        }
        NodeType::Element => {
            let tag = core::str::from_utf8(&node.tag[..node.tag_len]).unwrap_or("");

            match tag {
                "h1" => {
                    *y += 8;
                    for i in 0..node.child_count {
                        render_node(fb, dom, node.children[i], x, y, gw, gh, max_width);
                    }
                    *y += 4;
                }
                "h2" => {
                    *y += 6;
                    for i in 0..node.child_count {
                        render_node(fb, dom, node.children[i], x, y, gw, gh, max_width);
                    }
                    *y += 3;
                }
                "p" | "div" | "span" => {
                    for i in 0..node.child_count {
                        render_node(fb, dom, node.children[i], x, y, gw, gh, max_width);
                    }
                    *y += 4;
                }
                "br" => {
                    *y += gh as i32 + 2;
                }
                "hr" => {
                    if *y >= 0 && *y < 480 {
                        fb.fill_rect(x, *y as u32, max_width, 1, BORDER);
                    }
                    *y += 4;
                }
                "a" => {
                    // Links rendered in blue
                    for i in 0..node.child_count {
                        render_node_colored(fb, dom, node.children[i], x, y, gw, gh, max_width, LINK);
                    }
                }
                "b" | "strong" => {
                    // Bold - render in bright white
                    for i in 0..node.child_count {
                        render_node_colored(fb, dom, node.children[i], x, y, gw, gh, max_width, TEXT);
                    }
                }
                _ => {
                    // Generic element - just render children
                    for i in 0..node.child_count {
                        render_node(fb, dom, node.children[i], x, y, gw, gh, max_width);
                    }
                }
            }
        }
    }
}

/// Render a DOM node with a specific color
fn render_node_colored(
    fb: &mut Framebuffer,
    dom: &DomTree,
    node_idx: usize,
    x: u32,
    y: &mut i32,
    gw: u32,
    gh: u32,
    max_width: u32,
    color: Color,
) {
    let node = &dom.nodes[node_idx];
    match node.node_type {
        NodeType::Text => {
            if *y >= 0 && *y < 480 {
                let text = core::str::from_utf8(&node.text[..node.text_len]).unwrap_or("");
                render_text(fb, x, *y as u32, text, color, gw, gh);
            }
            *y += gh as i32 + 4;
        }
        NodeType::Element => {
            for i in 0..node.child_count {
                render_node_colored(fb, dom, node.children[i], x, y, gw, gh, max_width, color);
            }
        }
    }
}

/// Render text at pixel position
fn render_text(fb: &mut Framebuffer, x: u32, y: u32, text: &str, color: Color, gw: u32, gh: u32) {
    for (i, ch) in text.bytes().enumerate() {
        let px = x + i as u32 * gw;
        if px + gw > fb.width { break; }
        if y + gh > fb.height { continue; }
        crate::kernel::gpu::font::draw_ch(fb.base as usize, fb.stride, fb.bpp, px, y, ch, color);
    }
}
