//! PS/2 Mouse Driver
//!
//! Reads 3-byte packets from port 0x60 on IRQ12.
//! Tracks relative X/Y movement and button states.

use core::sync::atomic::{AtomicBool, Ordering};

const DATA_PORT: u16 = 0x60;
const STATUS_PORT: u16 = 0x64;

const OUTPUT_BUFFER: u8 = 0x01;
const INPUT_BUFFER: u8 = 0x02;

// Mouse protocol constants
const SET_CONFIG: u8 = 0x60;
const ENABLE_AUX: u8 = 0xA8;
const READ_CONFIG: u8 = 0x20;
const SET_DEFAULTS: u8 = 0xF6;
const ENABLE_DATA_REPORTING: u8 = 0xF4;
const ACK: u8 = 0xFA;
const RESEND: u8 = 0xFE;

/// Mouse state     updated atomically by IRQ12 handler.
pub struct MouseState {
    pub x: u32,
    pub y: u32,
    pub dx: i32,
    pub dy: i32,
    pub scroll: i8,
    pub left_button: bool,
    pub right_button: bool,
    pub middle_button: bool,
}

pub static mut MOUSE_STATE: MouseState = MouseState {
    x: 320,
    y: 240,
    dx: 0,
    dy: 0,
    scroll: 0,
    left_button: false,
    right_button: false,
    middle_button: false,
};

/// Previous left button state for rising-edge click detection
pub static mut PREV_LEFT: bool = false;

/// Packet assembly state machine
/// 0-3 = standard 3-byte mode; 4 = IntelliMouse 4-byte mode (with scroll)
static mut PKT_INDEX: u8 = 0;
static mut PKT_BYTE0: u8 = 0;
static mut PKT_BYTE1: u8 = 0;
static mut PKT_BYTE2: u8 = 0; // Y delta in 4-byte mode (byte 2)
static mut USE_FOUR_BYTE: bool = false;

static MOUSE_READY: AtomicBool = AtomicBool::new(false);

#[inline]
unsafe fn inb(port: u16) -> u8 {
    let val: u8;
    core::arch::asm!("in al, dx", out("al") val, in("dx") port);
    val
}

#[inline]
unsafe fn outb(port: u16, val: u8) {
    core::arch::asm!("out dx, al", in("dx") port, in("al") val);
}

/// Wait for PS/2 controller input buffer to be empty
unsafe fn wait_input() {
    for _ in 0..10000 {
        if inb(STATUS_PORT) & INPUT_BUFFER == 0 {
            break;
        }
    }
}

/// Wait for PS/2 controller output buffer to have data
unsafe fn wait_output() -> bool {
    for _ in 0..10000 {
        if inb(STATUS_PORT) & OUTPUT_BUFFER != 0 {
            return true;
        }
    }
    false
}

/// Send a byte to the PS/2 mouse, wait for ACK
unsafe fn mouse_write(val: u8) {
    // Tell controller we're sending to mouse
    wait_input();
    outb(STATUS_PORT, 0xD4);
    // Send the byte
    wait_input();
    outb(DATA_PORT, val);
    // Wait for ACK or resend
    for _ in 0..10 {
        if wait_output() {
            let resp = inb(DATA_PORT);
            if resp == ACK {
                return;
            }
            if resp == RESEND {
                wait_input();
                outb(STATUS_PORT, 0xD4);
                wait_input();
                outb(DATA_PORT, val);
            }
        }
    }
}

/// Read a byte from the PS/2 mouse
unsafe fn mouse_read() -> u8 {
    wait_input();
    outb(STATUS_PORT, 0xD4);
    wait_input();
    outb(DATA_PORT, 0xEB); // Read data
    if wait_output() {
        inb(DATA_PORT) // ACK
    } else {
        0
    }
}

/// Initialize the PS/2 mouse.
/// Must be called after keyboard init since they share the PS/2 controller.
pub fn init() {
    unsafe {
        // Step 1: Enable auxiliary device (mouse)
        wait_input();
        outb(STATUS_PORT, ENABLE_AUX);

        // Step 2: Read configuration byte
        wait_input();
        outb(STATUS_PORT, READ_CONFIG);
        if wait_output() {
            let cfg = inb(DATA_PORT);

            // Step 3: Enable IRQ12 (bit 1) and disable mouse translation (bit 5)
            let new_cfg = (cfg | 0x02) & !0x20;
            wait_input();
            outb(STATUS_PORT, SET_CONFIG);
            wait_input();
            outb(DATA_PORT, new_cfg);
        }

        // Step 4: Set defaults
        mouse_write(SET_DEFAULTS);
        // Consume ACK
        if wait_output() { let _ = inb(DATA_PORT); }

        // Step 5: Enable data reporting
        mouse_write(ENABLE_DATA_REPORTING);
        if wait_output() { let _ = inb(DATA_PORT); }

        // Step 6: Enable IntelliMouse scroll wheel (4-byte mode)
        // Magic sequence: Set sample rate 200     100     80
        mouse_write(0xF3); mouse_write(200);
        if wait_output() { let _ = inb(DATA_PORT); }
        mouse_write(0xF3); mouse_write(100);
        if wait_output() { let _ = inb(DATA_PORT); }
        mouse_write(0xF3); mouse_write(80);
        if wait_output() { let _ = inb(DATA_PORT); }
        USE_FOUR_BYTE = true;

        // Reset packet state
        PKT_INDEX = 0;

        MOUSE_READY.store(true, Ordering::Release);
        crate::kernel::io::early_print("[MOUSE] PS/2 mouse initialized (IntelliMouse scroll mode)\n");
    }
}

/// Called from IRQ12 (vector 0x2C) handler.
/// Reads one byte and assembles 3-byte (standard) or 4-byte (IntelliMouse) packets.
pub fn handle() {
    unsafe {
        if !MOUSE_READY.load(Ordering::Acquire) {
            return;
        }

        let byte = inb(DATA_PORT);

        match PKT_INDEX {
            0 => {
                if byte & 0x08 != 0 {
                    PKT_BYTE0 = byte;
                    PKT_INDEX = 1;
                }
            }
            1 => {
                PKT_BYTE1 = byte;
                PKT_INDEX = 2;
                // Don't save to PKT_BYTE2 yet   wait for index 2 handler to verify 4-byte mode
            }
            2 => {
                if USE_FOUR_BYTE {
                    PKT_INDEX = 3;
                    PKT_BYTE2 = byte; // save Y delta for 4-byte mode
                } else {
                    PKT_INDEX = 0;
                    decode_packet(PKT_BYTE0, PKT_BYTE1, byte, 0);
                }
            }
            3 => {
                PKT_INDEX = 0;
                decode_packet(PKT_BYTE0, PKT_BYTE1, PKT_BYTE2, byte as i8);
            }
            _ => { PKT_INDEX = 0; }
        }
    }
}

/// Decode a mouse packet and update state.
/// `b0..b2` = bytes 0..2 (status, X, Y), `scroll` = byte 3 or 0 for 3-byte mode.
unsafe fn decode_packet(b0: u8, b1: u8, b2: u8, scroll: i8) {
    let left = b0 & 0x01 != 0;
    let right = b0 & 0x02 != 0;
    let middle = b0 & 0x04 != 0;

    let mut dx = b1 as i8 as i32;
    let mut dy = b2 as i8 as i32;
    dy = -dy;

    if b0 & 0x40 != 0 { dx = dx.signum() * 127; }
    if b0 & 0x80 != 0 { dy = dy.signum() * 127; }

    let new_x = (MOUSE_STATE.x as i32 + dx).max(0).min(639) as u32;
    let new_y = (MOUSE_STATE.y as i32 + dy).max(0).min(479) as u32;

    MOUSE_STATE.x = new_x;
    MOUSE_STATE.y = new_y;
    MOUSE_STATE.dx = dx;
    MOUSE_STATE.dy = dy;
    MOUSE_STATE.scroll = scroll;
    MOUSE_STATE.left_button = left;
    MOUSE_STATE.right_button = right;
    MOUSE_STATE.middle_button = middle;
}

/// Returns true if mouse was initialized
pub fn is_ready() -> bool {
    MOUSE_READY.load(Ordering::Acquire)
}
