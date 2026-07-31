//! Agent Management UI — Create, edit, and manage AI agents
//!
//! GPU-rendered panel for viewing agent list, creating new agents,
//! editing agent properties, and monitoring agent activity.

use crate::kernel::gpu::buffer::{Buffer, Cell};
use crate::kernel::gpu::color::Color;
use crate::kernel::gpu::layout::Rect;
use crate::kernel::gpu::theme::{self, Theme};

// ── Constants ────────────────────────────────────────────────

const MAX_AGENTS: usize = 8;
const MAX_AGENT_NAME: usize = 32;
const MAX_AGENT_DESC: usize = 64;

// ── Agent Info ───────────────────────────────────────────────

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum AgentType {
    Coder,
    Reviewer,
    Architect,
    Debugger,
    Researcher,
    Custom,
}

impl AgentType {
    pub fn name(&self) -> &'static str {
        match self {
            AgentType::Coder => "Coder",
            AgentType::Reviewer => "Reviewer",
            AgentType::Architect => "Architect",
            AgentType::Debugger => "Debugger",
            AgentType::Researcher => "Researcher",
            AgentType::Custom => "Custom",
        }
    }

    pub fn icon(&self) -> char {
        match self {
            AgentType::Coder => 'C',
            AgentType::Reviewer => 'R',
            AgentType::Architect => 'A',
            AgentType::Debugger => 'D',
            AgentType::Researcher => 'R',
            AgentType::Custom => '*',
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum AgentStatus {
    Idle,
    Running,
    Error,
    Completed,
}

impl AgentStatus {
    pub fn symbol(&self) -> char {
        match self {
            AgentStatus::Idle => '.',
            AgentStatus::Running => '*',
            AgentStatus::Error => '!',
            AgentStatus::Completed => '+',
        }
    }

    pub fn color(&self, theme: &Theme) -> Color {
        match self {
            AgentStatus::Idle => theme.muted_foreground,
            AgentStatus::Running => theme.success,
            AgentStatus::Error => theme.error,
            AgentStatus::Completed => theme.info,
        }
    }
}

#[derive(Clone, Copy)]
pub struct AgentEntry {
    pub name: [u8; MAX_AGENT_NAME],
    pub name_len: usize,
    pub description: [u8; MAX_AGENT_DESC],
    pub desc_len: usize,
    pub agent_type: AgentType,
    pub status: AgentStatus,
    pub tokens_used: u32,
    pub budget: u32,
    pub task_count: u32,
}

impl AgentEntry {
    pub fn new(name: &str, desc: &str, agent_type: AgentType, budget: u32) -> Self {
        let nb = name.as_bytes();
        let nlen = if nb.len() < MAX_AGENT_NAME { nb.len() } else { MAX_AGENT_NAME - 1 };
        let mut name_buf = [0u8; MAX_AGENT_NAME];
        let mut i = 0;
        while i < nlen { name_buf[i] = nb[i]; i += 1; }

        let db = desc.as_bytes();
        let dlen = if db.len() < MAX_AGENT_DESC { db.len() } else { MAX_AGENT_DESC - 1 };
        let mut desc_buf = [0u8; MAX_AGENT_DESC];
        i = 0;
        while i < dlen { desc_buf[i] = db[i]; i += 1; }

        AgentEntry {
            name: name_buf, name_len: nlen,
            description: desc_buf, desc_len: dlen,
            agent_type,
            status: AgentStatus::Idle,
            tokens_used: 0,
            budget,
            task_count: 0,
        }
    }

    pub fn name_str(&self) -> &str {
        unsafe { core::str::from_utf8_unchecked(&self.name[..self.name_len]) }
    }

    pub fn desc_str(&self) -> &str {
        unsafe { core::str::from_utf8_unchecked(&self.description[..self.desc_len]) }
    }
}

// ── Agent UI Widget ──────────────────────────────────────────

pub struct AgentUi {
    pub active: bool,
    pub agents: [Option<AgentEntry>; MAX_AGENTS],
    pub agent_count: usize,
    pub selected: usize,
    pub view_mode: AgentViewMode,
    pub creating: bool,
    pub new_agent_name: [u8; MAX_AGENT_NAME],
    pub new_agent_name_len: usize,
    pub new_agent_type: usize,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum AgentViewMode {
    List,
    Detail,
    Create,
}

impl AgentUi {
    pub fn new() -> Self {
        crate::kernel::io::early_print("[AGENT] new() called\n");
        AgentUi {
            active: false,
            agents: [const { None }; MAX_AGENTS],
            agent_count: 0,
            selected: 0,
            view_mode: AgentViewMode::List,
            creating: false,
            new_agent_name: [0u8; MAX_AGENT_NAME],
            new_agent_name_len: 0,
            new_agent_type: 0,
        }
    }

    pub fn open(&mut self) {
        self.active = true;
        self.view_mode = AgentViewMode::List;
        self.selected = 0;
        self.populate_demo();
    }

    pub fn close(&mut self) {
        self.active = false;
    }

    fn populate_demo(&mut self) {
        if self.agent_count > 0 { return; }

        self.agents[0] = Some(AgentEntry::new("main-assistant", "General purpose AI assistant", AgentType::Custom, 100000));
        if let Some(ref mut a) = self.agents[0] { a.status = AgentStatus::Idle; a.tokens_used = 12500; a.task_count = 5; }
        self.agent_count = 1;

        self.agents[1] = Some(AgentEntry::new("code-reviewer", "Reviews code for quality and security", AgentType::Reviewer, 50000));
        if let Some(ref mut a) = self.agents[1] { a.status = AgentStatus::Running; a.tokens_used = 8200; a.task_count = 3; }
        self.agent_count = 2;

        self.agents[2] = Some(AgentEntry::new("debugger", "Helps find and fix bugs", AgentType::Debugger, 75000));
        if let Some(ref mut a) = self.agents[2] { a.status = AgentStatus::Completed; a.tokens_used = 15000; a.task_count = 8; }
        self.agent_count = 3;
    }

    pub fn handle_key(&mut self, ch: u8) -> AgentAction {
        match ch {
            0x1B => { // Escape
                if self.creating {
                    self.creating = false;
                    self.view_mode = AgentViewMode::List;
                    AgentAction::Redraw
                } else {
                    self.close();
                    AgentAction::Close
                }
            }
            b'1' => {
                self.view_mode = AgentViewMode::List;
                AgentAction::Redraw
            }
            b'2' => {
                self.view_mode = AgentViewMode::Detail;
                AgentAction::Redraw
            }
            b'n' | b'N' => {
                self.creating = true;
                self.view_mode = AgentViewMode::Create;
                self.new_agent_name_len = 0;
                self.new_agent_type = 0;
                AgentAction::Redraw
            }
            0x41 => { // Up
                if self.selected > 0 {
                    self.selected -= 1;
                    AgentAction::Redraw
                } else {
                    AgentAction::None
                }
            }
            0x42 => { // Down
                if self.agent_count > 0 && self.selected < self.agent_count - 1 {
                    self.selected += 1;
                    AgentAction::Redraw
                } else {
                    AgentAction::None
                }
            }
            0x43 | 0x44 => { // Left/Right - cycle agent type in create mode
                if self.creating {
                    self.new_agent_type = (self.new_agent_type + 1) % 6;
                    AgentAction::Redraw
                } else {
                    AgentAction::None
                }
            }
            b'\r' | b'\n' => {
                if self.creating && self.new_agent_name_len > 0 {
                    // Create the agent
                    let name = unsafe { core::str::from_utf8_unchecked(&self.new_agent_name[..self.new_agent_name_len]) };
                    let atype = match self.new_agent_type {
                        0 => AgentType::Coder,
                        1 => AgentType::Reviewer,
                        2 => AgentType::Architect,
                        3 => AgentType::Debugger,
                        4 => AgentType::Researcher,
                        _ => AgentType::Custom,
                    };
                    if self.agent_count < MAX_AGENTS {
                        self.agents[self.agent_count] = Some(AgentEntry::new(name, "Custom agent", atype, 50000));
                        self.agent_count += 1;
                    }
                    self.creating = false;
                    self.view_mode = AgentViewMode::List;
                    AgentAction::AgentCreated
                } else {
                    AgentAction::None
                }
            }
            0x08 => { // Backspace
                if self.creating && self.new_agent_name_len > 0 {
                    self.new_agent_name_len -= 1;
                    AgentAction::Redraw
                } else {
                    AgentAction::None
                }
            }
            c if c >= 0x20 && c < 0x7F => {
                if self.creating && self.new_agent_name_len < MAX_AGENT_NAME - 1 {
                    self.new_agent_name[self.new_agent_name_len] = c;
                    self.new_agent_name_len += 1;
                    AgentAction::Redraw
                } else {
                    AgentAction::None
                }
            }
            _ => AgentAction::None,
        }
    }

    pub fn render(&self, buffer: &mut Buffer, area: Rect, theme: &Theme) {
        let w = area.w;
        let h = area.h;
        if w < 20 || h < 8 { return; }

        // Dim background
        for y in area.y..area.y + area.h {
            for x in area.x..area.x + area.w {
                let cell = buffer.get_cell(x, y);
                buffer.set_cell(x, y, Cell::new(cell.ch, theme::ansi_color(theme, 0x08), cell.bg));
            }
        }

        // Modal box
        let mw = if w - 2 < 56 { w - 2 } else { 56 };
        let mh = if h - 2 < 22 { h - 2 } else { 22 };
        let mx = area.x + (w - mw) / 2;
        let my = area.y + (h - mh) / 2;

        // Shadow + Background + Border (same pattern as other modals)
        self.render_modal_frame(buffer, mx, my, mw, mh, theme);

        let bg = theme.popover;
        let bc = theme.ring;

        // Title
        let title = " AGENTS ";
        buffer.set_str(mx + 2, my, title, theme.accent, bg);

        // Tab bar
        let tab_y = my + 2;
        let tabs: [(&str, AgentViewMode); 3] = [
            ("List", AgentViewMode::List),
            ("Detail", AgentViewMode::Detail),
            ("Create", AgentViewMode::Create),
        ];
        let mut tab_x = mx + 2;
        for (name, mode) in tabs.iter() {
            let is_active = self.view_mode == *mode;
            let name_bytes = name.as_bytes();
            if is_active {
                for x in tab_x..tab_x + name_bytes.len() + 2 {
                    if x < mx + mw - 1 && x < buffer.width {
                        buffer.set_cell(x, tab_y, Cell::new(b' ', theme.popover, theme.accent));
                    }
                }
                if tab_x + 1 < buffer.width {
                    buffer.set_str(tab_x + 1, tab_y, name, theme.popover, theme.accent);
                }
            } else {
                if tab_x < buffer.width {
                    buffer.set_str(tab_x, tab_y, name, theme.muted_foreground, bg);
                }
            }
            tab_x += name_bytes.len() + 3;
        }

        // Divider
        let div_y = tab_y + 1;
        for x in (mx + 1)..(mx + mw - 1) {
            if x < area.x + area.w {
                buffer.set_cell(x, div_y, Cell::new(b'-', theme.border, bg));
            }
        }

        // Content
        let content_y = div_y + 1;
        let content_h = mh.saturating_sub(content_y - my + 2);

        match self.view_mode {
            AgentViewMode::List => self.render_list(buffer, mx + 1, content_y, mw - 2, content_h, theme),
            AgentViewMode::Detail => self.render_detail(buffer, mx + 1, content_y, mw - 2, content_h, theme),
            AgentViewMode::Create => self.render_create(buffer, mx + 1, content_y, mw - 2, content_h, theme),
        }

        // Footer
        if my + mh - 2 >= area.y && my + mh - 2 < area.y + area.h {
            let hint = b"1-3:View  Up/Down:Move  n:New  Enter:Select  Esc:Close";
            for (i, &b) in hint.iter().enumerate() {
                if i >= mw - 2 { break; }
                if mx + 1 + i < area.x + area.w {
                    buffer.set_cell(mx + 1 + i, my + mh - 2, Cell::new(b, theme.muted_foreground, bg));
                }
            }
        }
    }

    fn render_modal_frame(&self, buffer: &mut Buffer, mx: usize, my: usize, mw: usize, mh: usize, theme: &Theme) {
        let bg = theme.popover;
        let bc = theme.ring;

        // Shadow
        for y in (my + 1)..(my + mh + 1) {
            if y >= my + mh { break; }
            for x in (mx + 1)..(mx + mw + 1) {
                if x >= mx + mw { break; }
                buffer.set_cell(x, y, Cell::new(b' ', theme.foreground, Color::rgb(10, 10, 10)));
            }
        }

        // Background
        for y in my..(my + mh) {
            for x in mx..(mx + mw) {
                buffer.set_cell(x, y, Cell::new(b' ', theme.foreground, bg));
            }
        }

        // Border
        for x in mx..(mx + mw) {
            buffer.set_cell(x, my, Cell::new(b'-', bc, bg));
            buffer.set_cell(x, my + mh - 1, Cell::new(b'-', bc, bg));
        }
        for y in my..(my + mh) {
            buffer.set_cell(mx, y, Cell::new(b'|', bc, bg));
            if mx + mw - 1 < buffer.width {
                buffer.set_cell(mx + mw - 1, y, Cell::new(b'|', bc, bg));
            }
        }
        buffer.set_cell(mx, my, Cell::new(b'+', bc, bg));
        buffer.set_cell(mx + mw - 1, my, Cell::new(b'+', bc, bg));
        buffer.set_cell(mx, my + mh - 1, Cell::new(b'+', bc, bg));
        buffer.set_cell(mx + mw - 1, my + mh - 1, Cell::new(b'+', bc, bg));
    }

    fn render_list(&self, buffer: &mut Buffer, x: usize, y: usize, w: usize, h: usize, theme: &Theme) {
        let bg = theme.popover;

        if self.agent_count == 0 {
            let msg = b"No agents. Press 'n' to create one.";
            for (i, &b) in msg.iter().enumerate() {
                if i >= w { break; }
                if x + i < buffer.width {
                    buffer.set_cell(x + i, y, Cell::new(b, theme.muted_foreground, bg));
                }
            }
            return;
        }

        // Header
        let header = b"Name               Type        Status  Tokens";
        for (i, &b) in header.iter().enumerate() {
            if i >= w { break; }
            if x + i < buffer.width {
                buffer.set_cell(x + i, y, Cell::new(b, theme.muted_foreground, bg));
            }
        }

        for i in 0..h.saturating_sub(1).min(self.agent_count) {
            let row = y + 1 + i;
            if row >= y + h { break; }

            if let Some(ref agent) = self.agents[i] {
                let is_sel = i == self.selected;
                let row_bg = if is_sel { theme.secondary } else { bg };

                if is_sel {
                    for dx in 0..w {
                        if x + dx < buffer.width {
                            buffer.set_cell(x + dx, row, Cell::new(b' ', theme.foreground, theme.secondary));
                        }
                    }
                    if x < buffer.width {
                        buffer.set_cell(x, row, Cell::new(b'>', theme.accent, theme.secondary));
                    }
                }

                // Name
                let name = agent.name_str();
                for (j, &b) in name.as_bytes().iter().enumerate() {
                    if x + 2 + j >= x + w { break; }
                    if x + 2 + j < buffer.width {
                        buffer.set_cell(x + 2 + j, row, Cell::new(b, theme.foreground, row_bg));
                    }
                }

                // Type
                let type_str = agent.agent_type.name();
                let tx = x + 20;
                for (j, &b) in type_str.as_bytes().iter().enumerate() {
                    if tx + j >= x + w { break; }
                    if tx + j < buffer.width {
                        buffer.set_cell(tx + j, row, Cell::new(b, theme.info, row_bg));
                    }
                }

                // Status
                let sym = agent.status.symbol() as u8;
                let sym_color = agent.status.color(theme);
                let sx = x + 32;
                if sx < x + w && sx < buffer.width {
                    buffer.set_cell(sx, row, Cell::new(sym, sym_color, row_bg));
                }

                // Tokens
                let token_str = format_u32(agent.tokens_used);
                for (j, &b) in token_str.iter().enumerate() {
                    if b == 0 { break; }
                    if x + 38 + j >= x + w { break; }
                    if x + 38 + j < buffer.width {
                        buffer.set_cell(x + 38 + j, row, Cell::new(b, theme.muted_foreground, row_bg));
                    }
                }
            }
        }
    }

    fn render_detail(&self, buffer: &mut Buffer, x: usize, y: usize, w: usize, h: usize, theme: &Theme) {
        let bg = theme.popover;

        if self.selected >= self.agent_count {
            let msg = b"Select an agent from List view";
            for (i, &b) in msg.iter().enumerate() {
                if i >= w { break; }
                if x + i < buffer.width {
                    buffer.set_cell(x + i, y, Cell::new(b, theme.muted_foreground, bg));
                }
            }
            return;
        }

        if let Some(ref agent) = self.agents[self.selected] {
            let task_str = format_u32_str(agent.task_count);
            let token_str = format_u32_str(agent.tokens_used);
            let budget_str = format_u32_str(agent.budget);
            let status_str = match agent.status { AgentStatus::Idle => "Idle", AgentStatus::Running => "Running", AgentStatus::Error => "Error", AgentStatus::Completed => "Completed" };
            let fields: [(&str, &str); 6] = [
                ("Name:", agent.name_str()),
                ("Type:", agent.agent_type.name()),
                ("Status:", status_str),
                ("Tasks:", task_str),
                ("Tokens:", token_str),
                ("Budget:", budget_str),
            ];

            for (i, (label, value)) in fields.iter().enumerate() {
                if i >= h { break; }
                let row = y + i;

                // Label
                for (j, &b) in label.as_bytes().iter().enumerate() {
                    if x + j >= x + w { break; }
                    if x + j < buffer.width {
                        buffer.set_cell(x + j, row, Cell::new(b, theme.muted_foreground, bg));
                    }
                }

                // Value
                let vx = x + 12;
                for (j, &b) in value.as_bytes().iter().enumerate() {
                    if vx + j >= x + w { break; }
                    if vx + j < buffer.width {
                        buffer.set_cell(vx + j, row, Cell::new(b, theme.foreground, bg));
                    }
                }
            }

            // Description
            if h > 7 {
                let desc_row = y + 7;
                let desc_label = b"Description:";
                for (i, &b) in desc_label.iter().enumerate() {
                    if x + i >= x + w { break; }
                    if x + i < buffer.width {
                        buffer.set_cell(x + i, desc_row, Cell::new(b, theme.muted_foreground, bg));
                    }
                }
                let desc = agent.desc_str();
                for (j, &b) in desc.as_bytes().iter().enumerate() {
                    if x + 12 + j >= x + w { break; }
                    if x + 12 + j < buffer.width {
                        buffer.set_cell(x + 12 + j, desc_row, Cell::new(b, theme.foreground, bg));
                    }
                }
            }
        }
    }

    fn render_create(&self, buffer: &mut Buffer, x: usize, y: usize, w: usize, h: usize, theme: &Theme) {
        let bg = theme.popover;

        let title = b"Create New Agent";
        for (i, &b) in title.iter().enumerate() {
            if i >= w { break; }
            if x + i < buffer.width {
                buffer.set_cell(x + i, y, Cell::new(b, theme.accent, bg));
            }
        }

        // Name field
        let name_label = b"Name: ";
        for (i, &b) in name_label.iter().enumerate() {
            if x + i >= w { break; }
            if x + i < buffer.width {
                buffer.set_cell(x + i, y + 2, Cell::new(b, theme.muted_foreground, bg));
            }
        }
        let name = unsafe { core::str::from_utf8_unchecked(&self.new_agent_name[..self.new_agent_name_len]) };
        for (j, &b) in name.as_bytes().iter().enumerate() {
            if x + 6 + j >= x + w { break; }
            if x + 6 + j < buffer.width {
                buffer.set_cell(x + 6 + j, y + 2, Cell::new(b, theme.foreground, bg));
            }
        }
        // Cursor
        let cx = x + 6 + self.new_agent_name_len;
        if cx < x + w && cx < buffer.width {
            buffer.set_cell(cx, y + 2, Cell::new(b'_', theme.accent, bg));
        }

        // Type selector
        let type_label = b"Type: ";
        for (i, &b) in type_label.iter().enumerate() {
            if x + i >= w { break; }
            if x + i < buffer.width {
                buffer.set_cell(x + i, y + 4, Cell::new(b, theme.muted_foreground, bg));
            }
        }
        let types = ["Coder", "Reviewer", "Architect", "Debugger", "Researcher", "Custom"];
        let current_type = types[self.new_agent_type.min(5)];
        for (j, &b) in current_type.as_bytes().iter().enumerate() {
            if x + 6 + j >= x + w { break; }
            if x + 6 + j < buffer.width {
                buffer.set_cell(x + 6 + j, y + 4, Cell::new(b, theme.warning, bg));
            }
        }
        let hint = b" (Left/Right to change)";
        for (i, &b) in hint.iter().enumerate() {
            if x + 6 + current_type.len() + i >= x + w { break; }
            if x + 6 + current_type.len() + i < buffer.width {
                buffer.set_cell(x + 6 + current_type.len() + i, y + 4, Cell::new(b, theme.muted_foreground, bg));
            }
        }

        // Instructions
        if y + 6 < y + h {
            let line1 = b"Press Enter to create agent";
            for (j, &b) in line1.iter().enumerate() {
                if x + j >= x + w { break; }
                if x + j < buffer.width {
                    buffer.set_cell(x + j, y + 6, Cell::new(b, theme.muted_foreground, bg));
                }
            }
        }
        if y + 7 < y + h {
            let line2 = b"Press Esc to cancel";
            for (j, &b) in line2.iter().enumerate() {
                if x + j >= x + w { break; }
                if x + j < buffer.width {
                    buffer.set_cell(x + j, y + 7, Cell::new(b, theme.muted_foreground, bg));
                }
            }
        }
    }
}

fn format_u32(n: u32) -> [u8; 12] {
    let mut buf = [0u8; 12];
    if n == 0 { buf[0] = b'0'; return buf; }
    let mut tmp = [0u8; 10];
    let mut pos = 10;
    let mut v = n;
    while v > 0 { pos -= 1; tmp[pos] = b'0' + (v % 10) as u8; v /= 10; }
    let len = 10 - pos;
    buf[..len].copy_from_slice(&tmp[pos..]);
    buf
}

fn format_u32_str(n: u32) -> &'static str {
    static mut BUF: [u8; 12] = [0u8; 12];
    let buf = format_u32(n);
    unsafe {
        BUF = buf;
        let mut len = 0;
        while len < 12 && BUF[len] != 0 { len += 1; }
        core::str::from_utf8_unchecked(&BUF[..len])
    }
}

// ── Actions ──────────────────────────────────────────────────

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum AgentAction {
    None,
    Redraw,
    Close,
    AgentCreated,
}

pub fn init() {
    crate::kernel::io::early_print("[GPU_AGENTS] Agent UI initialized\n");
}
