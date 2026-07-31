//! VT100/ANSI Escape Sequence Parser — DEC ANSI state machine
//!
//! Implements the 4-state parser described at <https://vt100.net/emu/dec_ansi_parser>.
//! Processes ESC, CSI (Control Sequence Introducer), OSC (Operating System Command),
//! and SGR (Select Graphic Rendition) sequences for terminal emulation.
//!
//! # States
//!
//! - **Ground**: Normal printable characters and control chars (LF, CR, etc.)
//! - **Escape**: Saw `ESC` (0x1B), waiting for final byte or intermediate
//! - **CsiEntry**: Saw `ESC[`, collecting parameters before dispatch
//! - **OscString**: Saw `ESC]`, collecting string data
//!
//! CSI dispatch supports:
//! - Cursor movement (CUU, CUD, CUF, CUB, CUP)
//! - Erase (ED, EL)
//! - SGR (colours, bold, reverse, underline)
//! - DEC private modes (DECSET/DECRST via `?` prefix)
//! - DSR (Device Status Report) for cursor position
//!
//! OSC dispatch supports:
//! - Set window title (OSC 0;...)
//! - Set icon name (OSC 1;...)
//! - Set clipboard (OSC 52;...)

use super::color::Color;

// ── ANSI 16-colour palette (VGAg RUBBED MIT VIT) ──────────────────────────
const ANSI_COLORS: [Color; 16] = [
    Color::rgb(0,   0,   0),      // 0  Black
    Color::rgb(170, 0,   0),      // 1  Red
    Color::rgb(0,   170, 0),      // 2  Green
    Color::rgb(170, 170, 0),      // 3  Yellow
    Color::rgb(0,   0,   170),    // 4  Blue
    Color::rgb(170, 0,   170),    // 5  Magenta
    Color::rgb(0,   170, 170),    // 6  Cyan
    Color::rgb(170, 170, 170),    // 7  White (grey in non-bold)
    // Bright variants (bold colours)
    Color::rgb(85,  85,  85),     // 8  Bright Black (grey)
    Color::rgb(255, 85,  85),     // 9  Bright Red
    Color::rgb(85,  255, 85),     // 10 Bright Green
    Color::rgb(255, 255, 85),     // 11 Bright Yellow
    Color::rgb(85,  85,  255),    // 12 Bright Blue
    Color::rgb(255, 85,  255),    // 13 Bright Magenta
    Color::rgb(85,  255, 255),    // 14 Bright Cyan
    Color::rgb(255, 255, 255),    // 15 Bright White
];

/// Return an ANSI 16-colour palette entry by index (0-15).
pub const fn ansi_color(index: u8) -> Color {
    ANSI_COLORS[(index & 0x0F) as usize]
}

/// 256-colour cube lookup (6×6×6 colour cube).
/// Index 16-231 = 6×6×6 cube, index 232-255 = greyscale ramp.
pub fn color_256(index: u8) -> Color {
    match index {
        0..=15 => ANSI_COLORS[index as usize],
        16..=231 => {
            let n = index - 16;
            let r = (n / 36) as u8;
            let g = ((n / 6) % 6) as u8;
            let b = (n % 6) as u8;
            let expand = |v: u8| -> u8 { if v == 0 { 0 } else { 55 + v * 40 } };
            Color::rgb(expand(r), expand(g), expand(b))
        }
        232..=255 => {
            let grey = 8 + (index - 232) * 10;
            Color::rgb(grey, grey, grey)
        }
    }
}

/// Text attributes applied to a cell via SGR.
#[derive(Clone, Copy, Default)]
pub struct CellAttrs {
    pub bold:      bool,
    pub dim:       bool,
    pub italic:    bool,
    pub underline: bool,
    pub blink:     bool,
    pub reverse:   bool,
    pub strike:    bool,
}

/// Semantic colour for a terminal cell.
#[derive(Clone, Copy)]
pub enum TermColor {
    Default,
    Indexed(u8),     // 0-255 palette
    Rgb(u8, u8, u8), // True colour
}

impl Default for TermColor {
    fn default() -> Self { TermColor::Default }
}

impl TermColor {
    /// Resolve this colour (with an optional base default) to a concrete Color.
    /// For Foreground: the base is the default text colour.
    /// For Background: the base is the default background colour.
    pub fn resolve(&self, default_color: Color) -> Color {
        match *self {
            TermColor::Default => default_color,
            TermColor::Indexed(i) => color_256(i),
            TermColor::Rgb(r, g, b) => Color::rgb(r, g, b),
        }
    }
}

// ── Parser state machine ───────────────────────────────────────────────────

/// Parser state per DEC ANSI specification.
#[derive(Clone, Copy, PartialEq)]
enum VtState {
    Ground,
    Escape,
    EscapeIntermediate,
    CsiEntry,
    CsiParam,
    CsiIntermediate,
    CsiIgnore,
    OscString,
    DcsEntry,
    DcsParam,
    DcsIntermediate,
    DcsIgnore,
    DcsPassthrough,
    SosPmApcString, // SOS, PM, APC — unsupported, just consume
}

/// Dispatch actions the parser emits.
#[derive(Debug)]
pub enum VtAction<'a> {
    /// A character to print to the terminal grid.
    Print(u8),
    /// A control character (BEL, BS, TAB, LF, VT, FF, CR, SO, SI).
    Execute(u8),
    /// CSI sequence dispatched: params + final byte (e.g., b'm' for SGR).
    CsiDispatch(&'a [i32], u8),
    /// OSC string: raw bytes (window title, etc.).
    OscDispatch(&'a [u8]),
    /// Escape sequence with a final byte.
    EscDispatch(u8),
    /// DCS string passthrough (rarely used).
    DcsPut(&'a [u8]),
}

/// VT100 state machine — no allocations, fixed-size parameter array.
pub struct VtParser {
    state: VtState,

    // CSI accumulators
    params: [i32; 16],
    param_count: usize,
    intermediates: [u8; 4],
    intermediates_count: usize,
    private_marker: u8,  // e.g. b'?' for DEC private params

    // OSC accumulator
    osc_buf: [u8; 1024],
    osc_len: usize,

    // Temporary action buffer for CSI dispatch
    csi_final: u8,
    have_csi: bool,

    // DCS passthrough
    dcs_final: u8,
}

impl VtParser {
    pub const fn new() -> Self {
        VtParser {
            state: VtState::Ground,
            params: [0; 16],
            param_count: 0,
            intermediates: [0; 4],
            intermediates_count: 0,
            private_marker: 0,
            osc_buf: [0; 1024],
            osc_len: 0,
            csi_final: 0,
            have_csi: false,
            dcs_final: 0,
        }
    }

    /// Reset the parser to ground state (equivalent to ESC c RIS).
    pub fn reset(&mut self) {
        self.state = VtState::Ground;
        self.param_count = 0;
        self.intermediates_count = 0;
        self.private_marker = 0;
        self.osc_len = 0;
        self.have_csi = false;
    }

    /// Feed a single byte into the state machine.
    /// Returns `Some(VtAction)` when a complete sequence is recognized.
    pub fn advance<'a>(&'a mut self, byte: u8) -> Option<VtAction<'a>> {
        // Handle escape and control sequences in DCS passthrough.
        if self.state == VtState::DcsPassthrough {
            if byte == 0x1B {
                // ESC inside DCS: could be ST terminator
                self.state = VtState::Escape;
                // We don't return anything here; we'll handle the DCS termination
                // when we get the backslash
                return None;
            }
        }

        // Handle SOS/PM/APC string (consume until ESC\ or BEL/ST)
        if self.state == VtState::SosPmApcString {
            if byte == 0x1B {
                self.state = VtState::Escape;
                return None;
            }
            if byte == 0x07 || byte == 0x9C {
                self.state = VtState::Ground;
            }
            return None;
        }

        match self.state {
            VtState::Ground => self.on_ground(byte),
            VtState::Escape => self.on_escape(byte),
            VtState::EscapeIntermediate => self.on_escape_intermediate(byte),
            VtState::CsiEntry => self.on_csi_entry(byte),
            VtState::CsiParam => self.on_csi_param(byte),
            VtState::CsiIntermediate => self.on_csi_intermediate(byte),
            VtState::CsiIgnore => self.on_csi_ignore(byte),
            VtState::OscString => self.on_osc(byte),
            VtState::DcsEntry => self.on_dcs_entry(byte),
            VtState::DcsParam => self.on_dcs_param(byte),
            VtState::DcsIntermediate => self.on_dcs_intermediate(byte),
            VtState::DcsIgnore => self.on_dcs_ignore(byte),
            VtState::DcsPassthrough => {
                // Accumulate until ST (ESC \) or BEL
                if byte == b'\\' && false { // will be handled via Escape state
                    self.state = VtState::Ground;
                } else if byte == 0x07 || byte == 0x9C {
                    self.state = VtState::Ground;
                }
                None
            }
            VtState::SosPmApcString => None,
        }
    }

    // ── Ground state ──────────────────────────────────────────────────────

    fn on_ground<'a>(&'a mut self, byte: u8) -> Option<VtAction<'a>> {
        match byte {
            0x00..=0x17 | 0x19 | 0x1C..=0x1F => {
                // Execute: C0 control characters (excluding ESC 0x1B)
                Some(VtAction::Execute(byte))
            }
            0x18 | 0x1A => {
                // CAN / SUB — cancel sequence, stay in Ground
                Some(VtAction::Execute(byte))
            }
            0x1B => {
                // ESC — enter Escape state
                self.state = VtState::Escape;
                None
            }
            0x20..=0x7E => {
                // Printable ASCII (incl. \x20 space)
                Some(VtAction::Print(byte))
            }
            0x7F => {
                // DEL — ignore per DEC spec
                None
            }
            0x80..=0x8F => {
                // C1 controls (8-bit): ESC + byte-0x40 equivalent
                // Simplified: treat as Escape for supported ones
                match byte {
                    0x84 => Some(VtAction::Execute(b'\n')), // IND
                    0x85 => Some(VtAction::Execute(b'\n')), // NEL
                    0x88 => { // HTS — set tab stop, ignore
                        None
                    }
                    0x8D => Some(VtAction::Execute(0x0D)), // RI (actually reverse index)
                    0x8E => { // SS2 — ignore
                        None
                    }
                    0x8F => { // SS3 — ignore
                        None
                    }
                    _ => None,
                }
            }
            0x90 => {
                // DCS (8-bit)
                self.state = VtState::DcsEntry;
                None
            }
            0x91 => {
                // PU1 — ignore
                None
            }
            0x92 => {
                // PU2 — ignore
                None
            }
            0x93 => {
                // STS — ignore
                None
            }
            0x94 => {
                // CCH — cancel character, ignore
                None
            }
            0x95 => {
                // MW — message waiting, ignore
                None
            }
            0x96 => {
                // SPA — start of guarded area, ignore
                None
            }
            0x97 => {
                // EPA — end of guarded area, ignore
                None
            }
            0x98 => {
                // SOS — start of string
                self.state = VtState::SosPmApcString;
                None
            }
            0x99..=0x9A => {
                // SCI / CSI (8-bit)
                self.state = VtState::CsiEntry;
                None
            }
            0x9B => {
                // CSI (8-bit)
                self.state = VtState::CsiEntry;
                None
            }
            0x9C => {
                // ST — string terminator
                None
            }
            0x9D => {
                // OSC (8-bit)
                self.state = VtState::OscString;
                self.osc_len = 0;
                None
            }
            0x9E..=0x9F => {
                // PM / APC
                self.state = VtState::SosPmApcString;
                None
            }
            _ => None,
        }
    }

    // ── Escape state ──────────────────────────────────────────────────────

    fn on_escape<'a>(&'a mut self, byte: u8) -> Option<VtAction<'a>> {
        match byte {
            0x00..=0x17 | 0x19 | 0x1C..=0x1F => {
                // Execute in escape state
                self.state = VtState::Ground;
                Some(VtAction::Execute(byte))
            }
            0x18 | 0x1A => {
                // CAN/SUB → Ground
                self.state = VtState::Ground;
                Some(VtAction::Execute(byte))
            }
            0x1B => {
                // Double ESC → stay in Escape
                None
            }
            0x20..=0x2F => {
                // Intermediate bytes (space, #, %, etc.)
                self.intermediates[0] = byte;
                self.intermediates_count = 1;
                self.state = VtState::EscapeIntermediate;
                None
            }
            0x30..=0x4F => {
                // Final byte → dispatch escape sequence
                self.state = VtState::Ground;
                if byte == b'7' {
                    Some(VtAction::EscDispatch(b'7')) // DECSC
                } else if byte == b'8' {
                    Some(VtAction::EscDispatch(b'8')) // DECRC
                } else if byte == b'c' {
                    Some(VtAction::EscDispatch(b'c')) // RIS
                } else if byte == b'D' {
                    Some(VtAction::EscDispatch(b'D')) // IND
                } else if byte == b'E' {
                    Some(VtAction::EscDispatch(b'E')) // NEL
                } else if byte == b'H' {
                    Some(VtAction::EscDispatch(b'H')) // HTS
                } else if byte == b'M' {
                    Some(VtAction::EscDispatch(b'M')) // RI
                } else if byte == b'Z' {
                    Some(VtAction::EscDispatch(b'Z')) // DECID
                } else if byte == b'[' {
                    // CSI sequence
                    self.state = VtState::CsiEntry;
                    None
                } else if byte == b']' {
                    // OSC sequence
                    self.state = VtState::OscString;
                    self.osc_len = 0;
                    None
                } else if byte == b'P' {
                    // DCS sequence
                    self.state = VtState::DcsEntry;
                    None
                } else if byte == b'^' {
                    // PM sequence
                    self.state = VtState::SosPmApcString;
                    None
                } else if byte == b'_' {
                    // APC sequence
                    self.state = VtState::SosPmApcString;
                    None
                } else if byte == b'\\' {
                    // ST — string terminator
                    None
                } else {
                    // Unknown escape — dispatch the final byte
                    Some(VtAction::EscDispatch(byte))
                }
            }
            0x50..=0x5F => {
                // C1 controls as 7-bit escape sequences
                self.state = VtState::Ground;
                match byte {
                    0x5B => { // CSI (ESC [)
                        self.state = VtState::CsiEntry;
                        None
                    }
                    0x5C => { // ST (ESC \) — string terminator
                        None
                    }
                    0x5D => { // OSC (ESC ])
                        self.state = VtState::OscString;
                        self.osc_len = 0;
                        None
                    }
                    0x50 => { // DCS (ESC P)
                        self.state = VtState::DcsEntry;
                        None
                    }
                    0x5E => { // PM (ESC ^)
                        self.state = VtState::SosPmApcString;
                        None
                    }
                    0x5F => { // APC (ESC _)
                        self.state = VtState::SosPmApcString;
                        None
                    }
                    _ => None,
                }
            }
            0x60..=0x7E => {
                // Additional final bytes (uncommon)
                self.state = VtState::Ground;
                Some(VtAction::EscDispatch(byte))
            }
            0x7F => None,
            _ => {
                self.state = VtState::Ground;
                None
            }
        }
    }

    fn on_escape_intermediate<'a>(&'a mut self, byte: u8) -> Option<VtAction<'a>> {
        match byte {
            0x00..=0x17 | 0x19 | 0x1C..=0x1F => {
                self.state = VtState::Ground;
                Some(VtAction::Execute(byte))
            }
            0x18 | 0x1A => {
                self.state = VtState::Ground;
                Some(VtAction::Execute(byte))
            }
            0x1B => {
                self.state = VtState::Escape;
                None
            }
            0x20..=0x2F => {
                // More intermediate bytes (max 2 stored)
                if self.intermediates_count < 2 {
                    self.intermediates[self.intermediates_count] = byte;
                    self.intermediates_count += 1;
                }
                // Stay in EscapeIntermediate
                None
            }
            0x30..=0x7E => {
                // Final byte
                self.state = VtState::Ground;
                // Check for common sequences
                if byte == 0x7E {
                    // ST string terminator via C1 escape
                    None
                } else {
                    Some(VtAction::EscDispatch(byte))
                }
            }
            _ => {
                self.state = VtState::Ground;
                None
            }
        }
    }

    // ── CSI state handlers ─────────────────────────────────────────────────

    fn init_csi(&mut self) {
        self.param_count = 0;
        self.intermediates_count = 0;
        self.private_marker = 0;
    }

    /// Maximum number of CSI parameters we track (prevents overflow from seq like [2;999H).
    const MAX_CSI_PARAMS: usize = 16;

    fn csi_push_param(&mut self) {
        // BUG FIX: Guard against param buffer overflow.
        // Malformed CSI sequences (e.g. [2;999H) could push past array bounds.
        if self.param_count < Self::MAX_CSI_PARAMS {
            if self.param_count < self.params.len() {
                self.params[self.param_count] = 0;
            }
            self.param_count += 1;
        }
        // param_count stays at MAX_CSI_PARAMS if exceeded — extra params silently dropped.
    }

    fn csi_add_digit(&mut self, digit: u8) {
        if self.param_count == 0 {
            self.csi_push_param();
        }
        if self.param_count <= self.params.len() {
            let idx = self.param_count - 1;
            self.params[idx] = self.params[idx].saturating_mul(10).saturating_add(digit as i32);
        }
    }

    fn on_csi_entry<'a>(&'a mut self, byte: u8) -> Option<VtAction<'a>> {
        self.init_csi();
        match byte {
            0x00..=0x17 | 0x19 | 0x1C..=0x1F => {
                self.state = VtState::Ground;
                Some(VtAction::Execute(byte))
            }
            0x18 | 0x1A => {
                self.state = VtState::Ground;
                Some(VtAction::Execute(byte))
            }
            0x1B => {
                self.state = VtState::Escape;
                None
            }
            0x20..=0x2F => {
                // Intermediate or private marker
                if byte == b'<' || byte == b'=' || byte == b'>' || byte == b'?' {
                    self.private_marker = byte;
                } else if byte == b'!' || byte == b'"' || byte == b'#' || byte == b'$' || byte == b'%' || byte == b'&' || byte == b'\'' || byte == b'(' || byte == b')' || byte == b'*' || byte == b'+' || byte == b',' || byte == b'-' || byte == b'.' || byte == b'/' {
                    self.state = VtState::CsiIntermediate;
                    self.intermediates[0] = byte;
                    self.intermediates_count = 1;
                } else {
                    self.state = VtState::CsiIgnore;
                }
                None
            }
            0x30..=0x39 => {
                // Digit (0-9)
                self.state = VtState::CsiParam;
                self.csi_add_digit(byte - b'0');
                None
            }
            0x3A => {
                // Colon: parameter separator for sub-parameters
                // Simplified: push new param with 0
                self.state = VtState::CsiParam;
                self.csi_push_param();
                None
            }
            0x3B => {
                // Semicolon: parameter separator
                self.state = VtState::CsiParam;
                self.csi_push_param();
                None
            }
            0x3C..=0x3F => {
                // Private marker (< = > ?)
                self.private_marker = byte;
                self.state = VtState::CsiParam;
                None
            }
            0x40..=0x7E => {
                // Final byte (immediate dispatch)
                self.state = VtState::Ground;
                self.have_csi = true;
                self.csi_final = byte;
                // Ensure at least one param
                if self.param_count == 0 {
                    self.param_count = 1;
                    self.params[0] = 0;
                }
                Some(VtAction::CsiDispatch(&self.params[..self.param_count], byte))
            }
            0x7F => None,
            _ => {
                self.state = VtState::Ground;
                None
            }
        }
    }

    fn on_csi_param<'a>(&'a mut self, byte: u8) -> Option<VtAction<'a>> {
        match byte {
            0x00..=0x17 | 0x19 | 0x1C..=0x1F => {
                self.state = VtState::Ground;
                Some(VtAction::Execute(byte))
            }
            0x18 | 0x1A => {
                self.state = VtState::Ground;
                Some(VtAction::Execute(byte))
            }
            0x1B => {
                self.state = VtState::Escape;
                None
            }
            0x20..=0x2F => {
                // Intermediate byte
                self.intermediates[0] = byte;
                self.intermediates_count = 1;
                self.state = VtState::CsiIntermediate;
                None
            }
            0x30..=0x39 => {
                // Digit
                self.csi_add_digit(byte - b'0');
                None
            }
            0x3A => {
                // Sub-parameter separator
                self.csi_push_param();
                None
            }
            0x3B => {
                // Parameter separator
                self.csi_push_param();
                None
            }
            0x3C..=0x3F => {
                // Private marker
                self.private_marker = byte;
                None
            }
            0x40..=0x7E => {
                // Final byte
                self.state = VtState::Ground;
                if self.param_count == 0 {
                    self.param_count = 1;
                    self.params[0] = 0;
                }
                Some(VtAction::CsiDispatch(&self.params[..self.param_count], byte))
            }
            0x7F => None,
            _ => {
                self.state = VtState::Ground;
                None
            }
        }
    }

    fn on_csi_intermediate<'a>(&'a mut self, byte: u8) -> Option<VtAction<'a>> {
        match byte {
            0x00..=0x17 | 0x19 | 0x1C..=0x1F => {
                self.state = VtState::Ground;
                Some(VtAction::Execute(byte))
            }
            0x18 | 0x1A => {
                self.state = VtState::Ground;
                Some(VtAction::Execute(byte))
            }
            0x1B => {
                self.state = VtState::Escape;
                None
            }
            0x20..=0x2F => {
                // More intermediates (keep first one)
                None
            }
            0x30..=0x7E => {
                // Final byte
                self.state = VtState::Ground;
                Some(VtAction::CsiDispatch(&self.params[..self.param_count], byte))
            }
            0x7F => None,
            _ => {
                self.state = VtState::Ground;
                None
            }
        }
    }

    fn on_csi_ignore<'a>(&'a mut self, byte: u8) -> Option<VtAction<'a>> {
        match byte {
            0x18 | 0x1A => {
                self.state = VtState::Ground;
                None
            }
            0x1B => {
                self.state = VtState::Escape;
                None
            }
            0x40..=0x7E => {
                self.state = VtState::Ground;
                None
            }
            _ => None,
        }
    }

    // ── OSC state ─────────────────────────────────────────────────────────

    fn on_osc<'a>(&'a mut self, byte: u8) -> Option<VtAction<'a>> {
        match byte {
            0x1B => {
                // May be ST (ESC \) or abort
                // Store a temp marker — we'll check next byte
                self.state = VtState::Ground;
                // If we ended with ESC, the caller will see the ST byte next
                // Just dispatch what we have
                if self.osc_len > 0 {
                    self.state = VtState::Ground;
                    Some(VtAction::OscDispatch(&self.osc_buf[..self.osc_len]))
                } else {
                    None
                }
            }
            0x07 => {
                // BEL terminator
                self.state = VtState::Ground;
                if self.osc_len > 0 {
                    Some(VtAction::OscDispatch(&self.osc_buf[..self.osc_len]))
                } else {
                    None
                }
            }
            0x9C => {
                // ST (8-bit) terminator
                self.state = VtState::Ground;
                if self.osc_len > 0 {
                    Some(VtAction::OscDispatch(&self.osc_buf[..self.osc_len]))
                } else {
                    None
                }
            }
            0x18 | 0x1A => {
                // CAN/SUB abort sequence
                self.state = VtState::Ground;
                None
            }
            _ => {
                if self.osc_len < self.osc_buf.len() {
                    self.osc_buf[self.osc_len] = byte;
                    self.osc_len += 1;
                }
                None
            }
        }
    }

    // ── DCS state ─────────────────────────────────────────────────────────

    fn on_dcs_entry<'a>(&'a mut self, byte: u8) -> Option<VtAction<'a>> {
        self.init_csi();
        match byte {
            0x18 | 0x1A => {
                self.state = VtState::Ground;
                None
            }
            0x1B => {
                self.state = VtState::Escape;
                None
            }
            0x20..=0x2F => {
                self.state = VtState::DcsIntermediate;
                None
            }
            0x30..=0x39 => {
                self.state = VtState::DcsParam;
                self.csi_add_digit(byte - b'0');
                None
            }
            0x3B => {
                self.state = VtState::DcsParam;
                self.csi_push_param();
                None
            }
            0x3C..=0x3F => {
                self.state = VtState::DcsParam;
                None
            }
            0x40..=0x7E => {
                // Final byte → DCS passthrough
                self.state = VtState::DcsPassthrough;
                self.dcs_final = byte;
                None
            }
            _ => {
                self.state = VtState::Ground;
                None
            }
        }
    }

    fn on_dcs_param<'a>(&'a mut self, byte: u8) -> Option<VtAction<'a>> {
        match byte {
            0x18 | 0x1A | 0x1B => {
                self.state = VtState::Ground;
                None
            }
            0x30..=0x39 => {
                self.csi_add_digit(byte - b'0');
                None
            }
            0x3B => {
                self.csi_push_param();
                None
            }
            0x40..=0x7E => {
                self.state = VtState::DcsPassthrough;
                self.dcs_final = byte;
                None
            }
            _ => None,
        }
    }

    fn on_dcs_intermediate<'a>(&'a mut self, byte: u8) -> Option<VtAction<'a>> {
        match byte {
            0x18 | 0x1A | 0x1B => {
                self.state = VtState::Ground;
                None
            }
            0x40..=0x7E => {
                self.state = VtState::DcsPassthrough;
                None
            }
            _ => None,
        }
    }

    fn on_dcs_ignore<'a>(&'a mut self, byte: u8) -> Option<VtAction<'a>> {
        match byte {
            0x18 | 0x1A | 0x1B => {
                self.state = VtState::Ground;
                None
            }
            0x40..=0x7E => {
                self.state = VtState::Ground;
                None
            }
            _ => None,
        }
    }

    /// Helper: parse an OSC sequence to get the command number and string.
    pub fn parse_osc(data: &[u8]) -> Option<(u16, &[u8])> {
        if data.is_empty() { return None; }
        let mut i = 0;
        let mut num: u16 = 0;
        while i < data.len() && data[i].is_ascii_digit() {
            num = num * 10 + (data[i] - b'0') as u16;
            i += 1;
        }
        // Skip semicolon separator
        if i < data.len() && data[i] == b';' {
            i += 1;
        }
        Some((num, &data[i..]))
    }
}
