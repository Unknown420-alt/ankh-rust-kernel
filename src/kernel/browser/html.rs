//! Minimal HTML5 Parser for ANKH Kernel Browser
//! Parses HTML into a simple DOM tree for rendering

/// DOM node types
#[derive(Clone, Copy, PartialEq)]
pub enum NodeType {
    Element,
    Text,
}

/// A DOM node
pub struct DomNode {
    pub node_type: NodeType,
    pub tag: [u8; 32],       // Element tag name
    pub tag_len: usize,
    pub text: [u8; 256],     // Text content
    pub text_len: usize,
    pub children: [usize; 16], // Child node indices
    pub child_count: usize,
    pub attrs: [Attr; 8],    // Attributes
    pub attr_count: usize,
    pub parent: usize,       // Parent node index
}

pub struct Attr {
    pub name: [u8; 32],
    pub value: [u8; 128],
    pub name_len: usize,
    pub value_len: usize,
}

/// DOM tree
pub struct DomTree {
    pub nodes: [DomNode; 256],
    pub node_count: usize,
}

impl DomTree {
    pub fn new() -> Self {
        DomTree {
            nodes: [DomNode {
                node_type: NodeType::Element,
                tag: [0u8; 32],
                tag_len: 0,
                text: [0u8; 256],
                text_len: 0,
                children: [0; 16],
                child_count: 0,
                attrs: [Attr {
                    name: [0u8; 32],
                    value: [0u8; 128],
                    name_len: 0,
                    value_len: 0,
                }; 8],
                attr_count: 0,
                parent: 0,
            }; 256],
            node_count: 1, // Root node at index 0
        }
    }

    /// Allocate a new node
    fn alloc_node(&mut self) -> Option<usize> {
        if self.node_count >= 256 { return None; }
        let idx = self.node_count;
        self.node_count = Some(idx + 1);
        Some(idx)
    }

    /// Add a child to a parent node
    fn add_child(&mut self, parent: usize, child: usize) {
        if parent < 256 && self.nodes[parent].child_count < 16 {
            self.nodes[parent].children[self.nodes[parent].child_count] = child;
            self.nodes[parent].child_count += 1;
            self.nodes[child].parent = parent;
        }
    }

    /// Parse HTML into DOM tree
    pub fn parse(&mut self, html: &[u8]) {
        let mut i = 0;
        let mut current = 0usize;
        let mut in_tag = false;
        let mut tag_buf = [0u8; 32];
        let mut tag_len = 0;

        while i < html.len() {
            let ch = html[i];

            if ch == b'<' {
                // Start of tag - flush any pending text
                in_tag = true;
                tag_len = 0;
                i += 1;
                // Skip </ closing tags
                if i < html.len() && html[i] == b'/' {
                    i += 1;
                    // Skip to >
                    while i < html.len() && html[i] != b'>' { i += 1; }
                    if i < html.len() { i += 1; }
                    in_tag = false;
                    // Go back to parent
                    if current > 0 {
                        current = self.nodes[current].parent;
                    }
                    continue;
                }
            } else if ch == b'>' && in_tag {
                // End of tag - create element node
                in_tag = false;
                if let Some(idx) = self.alloc_node() {
                    self.nodes[idx].node_type = NodeType::Element;
                    self.nodes[idx].tag[..tag_len].copy_from_slice(&tag_buf[..tag_len]);
                    self.nodes[idx].tag_len = tag_len;
                    self.add_child(current, idx);
                    current = idx;
                }
                i += 1;
                continue;
            } else if in_tag {
                // Inside tag name
                if tag_len < 32 {
                    tag_buf[tag_len] = ch.to_ascii_lowercase();
                    tag_len += 1;
                }
                i += 1;
                continue;
            } else {
                // Text content
                let start = i;
                while i < html.len() && html[i] != b'<' { i += 1; }
                let text = &html[start..i];
                // Skip whitespace-only text
                if !text.iter().all(|&b| b == b' ' || b == b'\n' || b == b'\r' || b == b'\t') {
                    if let Some(idx) = self.alloc_node() {
                        self.nodes[idx].node_type = NodeType::Text;
                        let copy_len = text.len().min(256);
                        self.nodes[idx].text[..copy_len].copy_from_slice(&text[..copy_len]);
                        self.nodes[idx].text_len = copy_len;
                        self.add_child(current, idx);
                    }
                }
            }
        }
    }

    /// Get text content of a node and its children
    pub fn get_text(&self, idx: usize, buf: &mut [u8]) -> usize {
        let node = &self.nodes[idx];
        let mut pos = 0;

        if node.node_type == NodeType::Text {
            let len = node.text_len.min(buf.len());
            buf[..len].copy_from_slice(&node.text[..len]);
            pos = len;
        }

        for i in 0..node.child_count {
            let child_idx = node.children[i];
            if pos < buf.len() {
                let n = self.get_text(child_idx, &mut buf[pos..]);
                pos += n;
            }
        }

        pos
    }
}
