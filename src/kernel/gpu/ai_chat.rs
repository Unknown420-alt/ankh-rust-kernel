//! AI Chat Widget — GPU-rendered side panel for AI conversation
//!
//! Renders messages, input area, tool approval dialogs, and streaming
//! response indicators. Integrates with kernel ai_chat session manager
//! and ai_approval queue.

use crate::kernel::gpu::buffer::{Buffer, Cell};
use crate::kernel::gpu::color::Color;
use crate::kernel::gpu::layout::Rect;
use crate::kernel::gpu::theme::Theme;
use crate::kernel::gpu::widget_block::{Block, Borders};

// ── Constants ────────────────────────────────────────────────

const MAX_INPUT_LEN: usize = 256;
const MAX_VISIBLE_MESSAGES: usize = 16;
const MAX_MSG_LEN: usize = 512;
const MAX_TOOL_NAME: usize = 32;

// ── Message Role ─────────────────────────────────────────────

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Role {
    User,
    Assistant,
    Tool,
    System,
}

// ── Chat Message ─────────────────────────────────────────────

#[derive(Clone, Copy)]
pub struct Message {
    pub role: Role,
    pub text: [u8; MAX_MSG_LEN],
    pub text_len: usize,
    pub timestamp: u64,
}

impl Message {
    pub fn new(role: Role, text: &str, timestamp: u64) -> Self {
        let mut m = Message {
            role,
            text: [0u8; MAX_MSG_LEN],
            text_len: 0,
            timestamp,
        };
        let len = text.len().min(MAX_MSG_LEN - 1);
        m.text[..len].copy_from_slice(text.as_bytes());
        m.text_len = len;
        m
    }

    pub fn text_str(&self) -> &str {
        unsafe { core::str::from_utf8_unchecked(&self.text[..self.text_len]) }
    }
}

// ── Tool Call Display ────────────────────────────────────────

#[derive(Clone, Copy)]
pub struct ToolCall {
    pub tool_name: [u8; MAX_TOOL_NAME],
    pub tool_name_len: usize,
    pub args_preview: [u8; 64],
    pub args_preview_len: usize,
    pub status: ToolCallStatus,
    pub approval_id: Option<u64>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum ToolCallStatus {
    Running,
    Success,
    Failed,
    NeedsApproval,
}

impl ToolCall {
    pub fn new(name: &str, args: &str) -> Self {
        let mut tc = ToolCall {
            tool_name: [0u8; MAX_TOOL_NAME],
            tool_name_len: 0,
            args_preview: [0u8; 64],
            args_preview_len: 0,
            status: ToolCallStatus::Running,
            approval_id: None,
        };
        let nlen = name.len().min(MAX_TOOL_NAME - 1);
        tc.tool_name[..nlen].copy_from_slice(name.as_bytes());
        tc.tool_name_len = nlen;
        let alen = args.len().min(63);
        tc.args_preview[..alen].copy_from_slice(args.as_bytes());
        tc.args_preview_len = alen;
        tc
    }
}

// ── Approval Dialog ──────────────────────────────────────────

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum ApprovalChoice {
    Approve,
    Deny,
}

#[derive(Clone, Copy)]
pub struct ApprovalDialog {
    pub active: bool,
    pub approval_id: u64,
    pub tool_name: [u8; MAX_TOOL_NAME],
    pub tool_name_len: usize,
    pub description: [u8; 128],
    pub description_len: usize,
    pub choice: ApprovalChoice,
}

impl ApprovalDialog {
    pub const fn new() -> Self {
        ApprovalDialog {
            active: false,
            approval_id: 0,
            tool_name: [0u8; MAX_TOOL_NAME],
            tool_name_len: 0,
            description: [0u8; 128],
            description_len: 0,
            choice: ApprovalChoice::Approve,
        }
    }

    pub fn open(&mut self, approval_id: u64, tool: &str, desc: &str) {
        self.active = true;
        self.approval_id = approval_id;
        self.tool_name_len = 0;
        let nlen = tool.len().min(MAX_TOOL_NAME - 1);
        self.tool_name[..nlen].copy_from_slice(tool.as_bytes());
        self.tool_name_len = nlen;
        self.description_len = 0;
        let dlen = desc.len().min(127);
        self.description[..dlen].copy_from_slice(desc.as_bytes());
        self.description_len = dlen;
        self.choice = ApprovalChoice::Approve;
    }

    pub fn close(&mut self) {
        self.active = false;
    }
}

// ── Streaming State ──────────────────────────────────────────

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum StreamState {
    Idle,
    Streaming,
    ToolCall,
    Done,
}

// ── AI Chat Widget ───────────────────────────────────────────

pub struct AiChatWidget {
    pub messages: [Option<Message>; MAX_VISIBLE_MESSAGES],
    pub message_count: usize,
    pub input_buf: [u8; MAX_INPUT_LEN],
    pub input_len: usize,
    pub scroll_offset: usize,
    pub stream_state: StreamState,
    pub stream_buf: [u8; MAX_MSG_LEN],
    pub stream_len: usize,
    pub tool_calls: [Option<ToolCall>; 8],
    pub tool_call_count: usize,
    pub approval_dialog: ApprovalDialog,
    pub focused: bool,
    pub session_id: Option<u64>,
}

impl AiChatWidget {
    pub const fn new() -> Self {
        AiChatWidget {
            messages: [const { None }; MAX_VISIBLE_MESSAGES],
            message_count: 0,
            input_buf: [0u8; MAX_INPUT_LEN],
            input_len: 0,
            scroll_offset: 0,
            stream_state: StreamState::Idle,
            stream_buf: [0u8; MAX_MSG_LEN],
            stream_len: 0,
            tool_calls: [const { None }; 8],
            tool_call_count: 0,
            approval_dialog: ApprovalDialog::new(),
            focused: false,
            session_id: None,
        }
    }

    pub fn focus(&mut self) { self.focused = true; }
    pub fn unfocus(&mut self) { self.focused = false; }

    pub fn add_message(&mut self, role: Role, text: &str) {
        if self.message_count >= MAX_VISIBLE_MESSAGES {
            // Shift messages up (drop oldest)
            for i in 0..MAX_VISIBLE_MESSAGES - 1 {
                self.messages[i] = self.messages[i + 1];
            }
            self.message_count = MAX_VISIBLE_MESSAGES - 1;
        }
        let ts = crate::kernel::time::get_ticks();
        let msg = Message::new(role, text, ts);
        self.messages[self.message_count] = Some(msg);
        self.message_count += 1;
        // Auto-scroll to bottom
        self.scroll_to_bottom();
    }

    pub fn clear_messages(&mut self) {
        self.messages = [const { None }; MAX_VISIBLE_MESSAGES];
        self.message_count = 0;
        self.scroll_offset = 0;
    }

    pub fn start_stream(&mut self) {
        self.stream_state = StreamState::Streaming;
        self.stream_len = 0;
    }

    pub fn append_stream(&mut self, text: &str) {
        if self.stream_state == StreamState::Idle { return; }
        let bytes = text.as_bytes();
        let space = MAX_MSG_LEN - self.stream_len - 1;
        let copy_len = bytes.len().min(space);
        self.stream_buf[self.stream_len..self.stream_len + copy_len]
            .copy_from_slice(&bytes[..copy_len]);
        self.stream_len += copy_len;
        self.stream_buf[self.stream_len] = 0;
    }

    pub fn finish_stream(&mut self) {
        if self.stream_state == StreamState::Idle { return; }
        self.stream_state = StreamState::Idle;
        if self.stream_len > 0 {
            // Copy to local buffer to avoid borrow conflict
            let mut buf = [0u8; MAX_MSG_LEN];
            let len = self.stream_len;
            buf[..len].copy_from_slice(&self.stream_buf[..len]);
            let text = unsafe { core::str::from_utf8_unchecked(&buf[..len]) };
            self.add_message(Role::Assistant, text);
            self.stream_len = 0;
        }
    }

    pub fn add_tool_call(&mut self, name: &str, args: &str) {
        if self.tool_call_count >= 8 {
            for i in 0..7 { self.tool_calls[i] = self.tool_calls[i + 1]; }
            self.tool_call_count = 7;
        }
        self.tool_calls[self.tool_call_count] = Some(ToolCall::new(name, args));
        self.tool_call_count += 1;
    }

    pub fn update_tool_call(&mut self, index: usize, status: ToolCallStatus) {
        if index < self.tool_call_count {
            if let Some(ref mut tc) = self.tool_calls[index] {
                tc.status = status;
            }
        }
    }

    pub fn clear_tool_calls(&mut self) {
        self.tool_calls = [const { None }; 8];
        self.tool_call_count = 0;
    }

    pub fn input_push(&mut self, ch: u8) {
        if self.input_len < MAX_INPUT_LEN {
            self.input_buf[self.input_len] = ch;
            self.input_len += 1;
        }
    }

    pub fn input_pop(&mut self) -> bool {
        if self.input_len > 0 { self.input_len -= 1; true } else { false }
    }

    pub fn input_clear(&mut self) { self.input_len = 0; }

    pub fn input_str(&self) -> &str {
        unsafe { core::str::from_utf8_unchecked(&self.input_buf[..self.input_len]) }
    }

    pub fn scroll_up(&mut self, amount: usize) {
        self.scroll_offset = self.scroll_offset.saturating_add(amount);
    }

    pub fn scroll_down(&mut self, amount: usize) {
        if self.scroll_offset >= amount {
            self.scroll_offset -= amount;
        } else {
            self.scroll_offset = 0;
        }
    }

    pub fn scroll_to_bottom(&mut self) {
        self.scroll_offset = 0;
    }

    pub fn scroll_to_top(&mut self) {
        self.scroll_offset = self.message_count;
    }

    pub fn handle_key(&mut self, ch: u8) -> AiChatAction {
        // Handle approval dialog first
        if self.approval_dialog.active {
            return self.handle_approval_key(ch);
        }

        match ch {
            0x03 => {
                // Ctrl+C — clear input
                self.input_clear();
                AiChatAction::None
            }
            0x0C => {
                // Ctrl+L — clear chat
                self.clear_messages();
                AiChatAction::Redraw
            }
            0x15 => {
                // Ctrl+U — clear input line
                self.input_clear();
                AiChatAction::Redraw
            }
            0x0B => {
                // Ctrl+K — scroll up
                self.scroll_up(3);
                AiChatAction::Redraw
            }
            b'\r' => {
                // Enter — send message
                if self.input_len > 0 {
                    let action = AiChatAction::SendMessage;
                    self.input_clear();
                    action
                } else {
                    AiChatAction::None
                }
            }
            0x08 => {
                // Backspace
                self.input_pop();
                AiChatAction::Redraw
            }
            0x1B => {
                // Escape — exit chat
                AiChatAction::Close
            }
            c if c >= 0x20 && c < 0x7F => {
                self.input_push(c);
                AiChatAction::Redraw
            }
            _ => AiChatAction::None,
        }
    }

    fn handle_approval_key(&mut self, ch: u8) -> AiChatAction {
        match ch {
            b'1' | b'y' | b'Y' => {
                self.approval_dialog.choice = ApprovalChoice::Approve;
                let id = self.approval_dialog.approval_id;
                self.approval_dialog.close();
                AiChatAction::ApproveTool(id)
            }
            b'2' | b'n' | b'N' => {
                self.approval_dialog.choice = ApprovalChoice::Deny;
                let id = self.approval_dialog.approval_id;
                self.approval_dialog.close();
                AiChatAction::DenyTool(id)
            }
            0x1B => {
                // Escape — deny and close
                let id = self.approval_dialog.approval_id;
                self.approval_dialog.close();
                AiChatAction::DenyTool(id)
            }
            _ => AiChatAction::None,
        }
    }

    pub fn render(&self, buffer: &mut Buffer, area: Rect, theme: &Theme) {
        let w = area.w;
        let h = area.h;

        if w < 10 || h < 5 { return; }

        // ── Outer block with title ──
        let title_color = if self.focused { theme.accent } else { theme.muted_foreground };
        let border_color = if self.focused { theme.ring } else { theme.border };

        let mut block = Block::new();
        let title = b"AI Assistant";
        block.title[..title.len()].copy_from_slice(title);
        block.title_len = title.len();
        block.borders = Borders::ALL;
        block.border_color = border_color;
        block.title_color = title_color;
        block.bg = theme.card;
        let inner = block.render(area, buffer);

        if inner.w < 6 || inner.h < 3 { return; }

        // ── Messages area (top) ──
        let input_h: usize = 3; // "> input_\n"
        let msg_h = inner.h.saturating_sub(input_h + 1); // +1 for divider
        let msg_area = Rect::new(inner.x, inner.y, inner.w, msg_h);

        // ── Render messages ──
        self.render_messages(buffer, msg_area, theme);

        // ── Divider line ──
        let div_y = msg_area.y + msg_h;
        for x in 0..inner.w {
            buffer.set_cell(inner.x + x, div_y, Cell::new(b'-', theme.border, theme.card));
        }

        // ── Input area ──
        let input_y = div_y + 1;
        if input_y + input_h <= inner.y + inner.h {
            self.render_input(buffer, inner.x, input_y, inner.w, input_h, theme);
        }

        // ── Approval dialog (overlay) ──
        if self.approval_dialog.active {
            self.render_approval_dialog(buffer, area, theme);
        }
    }

    fn render_messages(&self, buffer: &mut Buffer, area: Rect, theme: &Theme) {
        if area.w < 4 || area.h < 1 { return; }

        // Count renderable items (messages + tool calls)
        let mut items: [RenderItem; MAX_VISIBLE_MESSAGES] = [RenderItem::Msg(0); MAX_VISIBLE_MESSAGES];
        let mut item_count = 0;

        for i in 0..self.message_count {
            if item_count >= MAX_VISIBLE_MESSAGES { break; }
            items[item_count] = RenderItem::Msg(i);
            item_count += 1;
        }

        // Render from bottom up, respecting scroll_offset
        let mut y = area.y + area.h;
        let mut rendered = 0usize;
        let mut idx = item_count;

        while idx > 0 && y > area.y {
            idx -= 1;
            match items[idx] {
                RenderItem::Msg(msg_idx) => {
                    if let Some(ref msg) = self.messages[msg_idx] {
                        let lines_needed = self.count_lines(msg, area.w.saturating_sub(4));
                        if rendered < self.scroll_offset {
                            rendered += lines_needed;
                            continue;
                        }
                        if y >= lines_needed {
                            y -= lines_needed;
                            self.render_message_lines(buffer, msg, area.x + 2, y + 1, area.w.saturating_sub(4), theme);
                        } else {
                            break;
                        }
                    }
                }
                RenderItem::Tool(tc_idx) => {
                    if tc_idx < self.tool_call_count {
                        if let Some(ref tc) = self.tool_calls[tc_idx] {
                            if rendered < self.scroll_offset {
                                rendered += 1;
                                continue;
                            }
                            if y > area.y {
                                y -= 1;
                                self.render_tool_call_line(buffer, tc, area.x + 2, y + 1, area.w.saturating_sub(4), theme);
                            }
                        }
                    }
                }
            }
        }
    }

    fn count_lines(&self, msg: &Message, max_w: usize) -> usize {
        if max_w == 0 { return 1; }
        let text = msg.text_str();
        let prefix_len = match msg.role {
            Role::User => 4,       // "You: "
            Role::Assistant => 4,  // "AI:  "
            Role::Tool => 6,       // "[Tool]"
            Role::System => 5,     // "[Sys]"
        };
        let content_w = max_w.saturating_sub(prefix_len);
        if content_w == 0 { return 1; }
        let text_len = text.len();
        let mut lines = 1usize;
        if text_len > content_w {
            lines += (text_len - content_w + content_w - 1) / content_w;
        }
        lines.max(1)
    }

    fn render_message_lines(&self, buffer: &mut Buffer, msg: &Message, x: usize, y: usize, max_w: usize, theme: &Theme) {
        let (prefix, color) = match msg.role {
            Role::User => ("You: ", theme.accent),
            Role::Assistant => ("AI:  ", theme.success),
            Role::Tool => ("[Tool] ", theme.warning),
            Role::System => ("[Sys] ", theme.muted_foreground),
        };

        let text = msg.text_str();
        let prefix_bytes = prefix.as_bytes();

        // Write prefix
        let mut cx = x;
        let mut written = 0;
        for &b in prefix_bytes {
            if cx >= x + max_w { break; }
            buffer.set_cell(cx, y, Cell::new(b, color, theme.card));
            cx += 1;
            written += 1;
        }

        // Word-wrap text
        let text_bytes = text.as_bytes();
        let content_w = max_w.saturating_sub(written);
        if content_w == 0 { return; }

        let mut pos = 0;
        let mut first_line = true;
        while pos < text_bytes.len() {
            let line_w = if first_line { content_w } else { max_w };
            let end = (pos + line_w).min(text_bytes.len());

            // Find word boundary if possible
            let mut line_end = end;
            if end < text_bytes.len() {
                // Look for space to break at
                let mut search_from = pos + line_w / 2;
                if search_from >= end { search_from = pos; }
                for i in (search_from..end).rev() {
                    if text_bytes[i] == b' ' || text_bytes[i] == b'\n' {
                        line_end = i + 1;
                        break;
                    }
                }
            }

            if !first_line {
                // New line for wrapped text
                // (y position already accounts for this via count_lines)
            }

            let line_text = &text_bytes[pos..line_end];
            let draw_x = if first_line { cx } else { x };
            for (i, &b) in line_text.iter().enumerate() {
                if draw_x + i >= x + max_w { break; }
                let ch = if b == b'\n' { b' ' } else { b };
                let fg = if b == b'\n' { theme.muted_foreground } else { theme.foreground };
                buffer.set_cell(draw_x + i, y, Cell::new(ch, fg, theme.card));
            }

            pos = line_end;
            first_line = false;
            // Skip trailing space on wrap
            if pos < text_bytes.len() && text_bytes[pos] == b' ' {
                pos += 1;
            }
        }
    }

    fn render_tool_call_line(&self, buffer: &mut Buffer, tc: &ToolCall, x: usize, y: usize, max_w: usize, theme: &Theme) {
        let (status_ch, status_color) = match tc.status {
            ToolCallStatus::Running => ('*', theme.warning),
            ToolCallStatus::Success => ('+', theme.success),
            ToolCallStatus::Failed => ('x', theme.error),
            ToolCallStatus::NeedsApproval => ('?', theme.accent),
        };

        let name = unsafe { core::str::from_utf8_unchecked(&tc.tool_name[..tc.tool_name_len]) };

        let mut cx = x;
        // Status indicator
        buffer.set_cell(cx, y, Cell::new(b'[', theme.muted_foreground, theme.card));
        cx += 1;
        buffer.set_cell(cx, y, Cell::new(status_ch as u8, status_color, theme.card));
        cx += 1;
        buffer.set_cell(cx, y, Cell::new(b']', theme.muted_foreground, theme.card));
        cx += 1;
        buffer.set_cell(cx, y, Cell::new(b' ', theme.muted_foreground, theme.card));
        cx += 1;

        // Tool name
        for &b in name.as_bytes() {
            if cx >= x + max_w { break; }
            buffer.set_cell(cx, y, Cell::new(b, theme.warning, theme.card));
            cx += 1;
        }
    }

    fn render_input(&self, buffer: &mut Buffer, x: usize, y: usize, w: usize, h: usize, _theme: &Theme) {
        // Simple input line at bottom of chat
        if h < 1 || w < 4 { return; }

        // Input prefix
        buffer.set_cell(x, y, Cell::new(b'>', _theme.accent, _theme.card));
        buffer.set_cell(x + 1, y, Cell::new(b' ', _theme.foreground, _theme.card));

        // Input text
        let input_text = self.input_str();
        let input_bytes = input_text.as_bytes();
        let max_input_w = w.saturating_sub(3); // "> " + cursor
        for i in 0..max_input_w.min(input_bytes.len()) {
            buffer.set_cell(x + 2 + i, y, Cell::new(input_bytes[i], _theme.foreground, _theme.card));
        }

        // Cursor
        let cursor_x = x + 2 + input_bytes.len().min(max_input_w);
        if cursor_x < x + w {
            buffer.set_cell(cursor_x, y, Cell::new(b'_', _theme.accent, _theme.card));
        }

        // Stream indicator
        if self.stream_state == StreamState::Streaming {
            let dot_y = y + 1;
            if dot_y < y + h {
                let dots = b"AI is thinking...";
                for (i, &b) in dots.iter().enumerate() {
                    if x + 2 + i >= x + w { break; }
                    buffer.set_cell(x + 2 + i, dot_y, Cell::new(b, _theme.muted_foreground, _theme.card));
                }
            }
        }

        // Tool calls indicator
        if self.tool_call_count > 0 {
            let tc_y = y + 2;
            if tc_y < y + h {
                let label = b"Tools: ";
                for (i, &b) in label.iter().enumerate() {
                    if x + 2 + i >= x + w { break; }
                    buffer.set_cell(x + 2 + i, tc_y, Cell::new(b, _theme.muted_foreground, _theme.card));
                }
                let mut cx = x + 2 + label.len();
                for tc_opt in self.tool_calls.iter().take(self.tool_call_count) {
                    if let Some(ref tc) = tc_opt {
                        let name = unsafe { core::str::from_utf8_unchecked(&tc.tool_name[..tc.tool_name_len]) };
                        for &b in name.as_bytes() {
                            if cx >= x + w { break; }
                            buffer.set_cell(cx, tc_y, Cell::new(b, _theme.warning, _theme.card));
                            cx += 1;
                        }
                        if cx < x + w {
                            buffer.set_cell(cx, tc_y, Cell::new(b' ', _theme.foreground, _theme.card));
                            cx += 1;
                        }
                    }
                }
            }
        }
    }

    fn render_approval_dialog(&self, buffer: &mut Buffer, area: Rect, theme: &Theme) {
        // Centered dialog overlay
        let dw: usize = 48.min(area.w.saturating_sub(4));
        let dh: usize = 8.min(area.h.saturating_sub(2));
        let dx = area.x + (area.w - dw) / 2;
        let dy = area.y + (area.h - dh) / 2;

        // Shadow
        for y in (dy + 1)..(dy + dh + 1).min(area.y + area.h) {
            for x in (dx + 1)..(dx + dw + 1).min(area.x + area.w) {
                buffer.set_cell(x, y, Cell::new(b' ', theme.foreground, Color::rgb(10, 10, 10)));
            }
        }

        // Background
        for y in dy..(dy + dh).min(area.y + area.h) {
            for x in dx..(dx + dw).min(area.x + area.w) {
                buffer.set_cell(x, y, Cell::new(b' ', theme.foreground, theme.popover));
            }
        }

        // Border
        let bc = theme.warning;
        let bg = theme.popover;
        for x in dx..(dx + dw).min(area.x + area.w) {
            buffer.set_cell(x, dy, Cell::new(b'-', bc, bg));
            if dy + dh - 1 < area.y + area.h {
                buffer.set_cell(x, dy + dh - 1, Cell::new(b'-', bc, bg));
            }
        }
        for y in dy..(dy + dh).min(area.y + area.h) {
            buffer.set_cell(dx, y, Cell::new(b'|', bc, bg));
            if dx + dw - 1 < area.x + area.w {
                buffer.set_cell(dx + dw - 1, y, Cell::new(b'|', bc, bg));
            }
        }
        buffer.set_cell(dx, dy, Cell::new(b'+', bc, bg));
        buffer.set_cell((dx + dw - 1).min(area.x + area.w - 1), dy, Cell::new(b'+', bc, bg));
        buffer.set_cell(dx, (dy + dh - 1).min(area.y + area.h - 1), Cell::new(b'+', bc, bg));
        buffer.set_cell((dx + dw - 1).min(area.x + area.w - 1), (dy + dh - 1).min(area.y + area.h - 1), Cell::new(b'+', bc, bg));

        // Title
        let title = " APPROVAL REQUIRED ";
        let tx = dx + (dw - title.len()) / 2;
        buffer.set_str(tx, dy, title, theme.warning, bg);

        // Tool name
        let tool = unsafe { core::str::from_utf8_unchecked(&self.approval_dialog.tool_name[..self.approval_dialog.tool_name_len]) };
        buffer.set_str(dx + 2, dy + 2, "Tool: ", theme.muted_foreground, bg);
        let tool_x = dx + 8;
        for (i, &b) in tool.as_bytes().iter().enumerate() {
            if tool_x + i >= dx + dw - 1 { break; }
            buffer.set_cell(tool_x + i, dy + 2, Cell::new(b, theme.warning, bg));
        }

        // Description
        let desc = unsafe { core::str::from_utf8_unchecked(&self.approval_dialog.description[..self.approval_dialog.description_len]) };
        buffer.set_str(dx + 2, dy + 3, "Action: ", theme.muted_foreground, bg);
        let desc_x = dx + 10;
        let desc_bytes = desc.as_bytes();
        let max_desc = dw.saturating_sub(12);
        for i in 0..max_desc.min(desc_bytes.len()) {
            buffer.set_cell(desc_x + i, dy + 3, Cell::new(desc_bytes[i], theme.foreground, bg));
        }

        // Choices
        let choice_y = dy + 5;
        let sel = self.approval_dialog.choice;

        // Approve
        let (a_fg, a_bg) = if sel == ApprovalChoice::Approve {
            (theme.popover, theme.success)
        } else {
            (theme.muted_foreground, theme.card)
        };
        let approve_str = " [1] Approve ";
        let ax = dx + 2;
        for (i, &b) in approve_str.as_bytes().iter().enumerate() {
            if ax + i >= dx + dw - 1 { break; }
            buffer.set_cell(ax + i, choice_y, Cell::new(b, a_fg, a_bg));
        }

        // Deny
        let (d_fg, d_bg) = if sel == ApprovalChoice::Deny {
            (theme.popover, theme.error)
        } else {
            (theme.muted_foreground, theme.card)
        };
        let deny_str = " [2] Deny ";
        let den_x = dx + 18;
        for (i, &b) in deny_str.as_bytes().iter().enumerate() {
            if den_x + i >= dx + dw - 1 { break; }
            buffer.set_cell(den_x + i, choice_y, Cell::new(b, d_fg, d_bg));
        }

        // Hint
        let hint = "1/Y=Approve  2/N=Deny  Esc=Deny";
        let hx = dx + (dw - hint.len()) / 2;
        for (i, &b) in hint.as_bytes().iter().enumerate() {
            if hx + i >= dx + dw - 1 { break; }
            buffer.set_cell(hx + i, dy + dh - 2, Cell::new(b, theme.muted_foreground, bg));
        }
    }
}

enum RenderItem {
    Msg(usize),
    Tool(usize),
}

impl Copy for RenderItem {}
impl Clone for RenderItem {
    fn clone(&self) -> Self { *self }
}

// ── Actions ──────────────────────────────────────────────────

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum AiChatAction {
    None,
    Redraw,
    SendMessage,
    Close,
    ApproveTool(u64),
    DenyTool(u64),
}

// ── Public helpers ───────────────────────────────────────────

pub fn init() {
    crate::kernel::io::early_print("[GPU_AI_CHAT] Chat widget initialized\n");
}
