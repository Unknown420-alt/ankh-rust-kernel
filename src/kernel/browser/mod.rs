//! Built-in Web Browser for ANKH Kernel
//! HTTP client + HTML parser + framebuffer renderer

pub mod css;
pub mod http;
pub mod html;
pub mod layout;
pub mod render;

/// Browser state
pub struct Browser {
    pub url: [u8; 256],
    pub url_len: usize,
    pub title: [u8; 128],
    pub title_len: usize,
    pub scroll_y: i32,
    pub loading: bool,
    pub dom: html::DomTree,
    pub page_width: u32,
    pub page_height: u32,
    pub stylesheet: css::Stylesheet,
}

impl Browser {
    pub fn new() -> Self {
        Browser {
            url: [0u8; 256],
            url_len: 0,
            title: [0u8; 128],
            title_len: 0,
            scroll_y: 0,
            loading: false,
            dom: html::DomTree::new(),
            page_width: 640,
            page_height: 480,
            stylesheet: css::Stylesheet::new(),
        }
    }

    /// Navigate to a URL
    pub fn navigate(&mut self, url: &str) {
        let url_bytes = url.as_bytes();
        let copy_len = url_bytes.len().min(255);
        self.url[..copy_len].copy_from_slice(&url_bytes[..copy_len]);
        self.url_len = copy_len;
        self.loading = true;
        self.scroll_y = 0;

        // Fetch the page
        if let Some(resp) = http::http_get(url) {
            let body = http::extract_body(&resp);
            self.dom.parse(body);
            self.loading = false;

            // Extract inline CSS from <style> tags in the DOM
            self.extract_and_parse_css(body);

            // Extract title from DOM
            self.extract_title();
        } else {
            self.loading = false;
            // Show error page
            self.dom.node_count = 1;
            if let Some(idx) = self.dom.alloc_node() {
                self.dom.nodes[idx].node_type = html::NodeType::Text;
                let msg = b"Failed to connect to server";
                self.dom.nodes[idx].text[..msg.len()].copy_from_slice(msg);
                self.dom.nodes[idx].text_len = msg.len();
                self.dom.add_child(0, idx);
            }
        }
    }

    /// Extract page title from DOM
    fn extract_title(&mut self) {
        // Simple: look for <title> tag content
        for i in 1..self.dom.node_count {
            let node = &self.dom.nodes[i];
            if node.node_type == html::NodeType::Element && node.tag[..node.tag_len] == *b"title" {
                // Get text of first child
                if node.child_count > 0 {
                    let child = &self.dom.nodes[node.children[0]];
                    if child.node_type == html::NodeType::Text {
                        let copy_len = child.text_len.min(127);
                        self.title[..copy_len].copy_from_slice(&child.text[..copy_len]);
                        self.title_len = copy_len;
                    }
                }
                break;
            }
        }
    }

    /// Scroll down
    pub fn scroll_down(&mut self, amount: i32) {
        self.scroll_y = (self.scroll_y + amount).min(self.page_height as i32 - 400);
    }

    /// Scroll up
    pub fn scroll_up(&mut self, amount: i32) {
        self.scroll_y = (self.scroll_y - amount).max(0);
    }

    /// Extract and parse inline CSS from <style> tags in the HTML body
    fn extract_and_parse_css(&mut self, html: &[u8]) {
        // Look for <style>...</style> blocks
        let mut i = 0;
        while i + 14 < html.len() {
            // Find opening <style> or <style
            if &html[i..i + 7] == b"<style>" {
                let css_start = i + 7;
                // Find closing </style>
                let mut j = css_start;
                while j + 8 <= html.len() {
                    if &html[j..j + 8] == b"</style>" {
                        self.stylesheet.parse(&html[css_start..j]);
                        break;
                    }
                    j += 1;
                }
                i = j + 8;
            } else {
                i += 1;
            }
        }
    }
}
