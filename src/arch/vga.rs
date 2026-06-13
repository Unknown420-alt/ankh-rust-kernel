//! VGA Text Mode Driver

pub mod vga {
    pub const VGA_BUFFER: *mut u16 = 0xB8000 as *mut u16;
    pub const WIDTH: usize = 80;
    pub const HEIGHT: usize = 25;

    pub const COLOR_BLACK: u8 = 0;
    pub const COLOR_LIGHTGRAY: u8 = 7;

    pub struct Screen {
        pub x: usize,
        pub y: usize,
        pub color: u8,
    }

    impl Screen {
        pub const fn new() -> Self {
            Screen {
                x: 0,
                y: 0,
                color: (COLOR_BLACK << 4) | COLOR_LIGHTGRAY,
            }
        }

        pub fn clear(&mut self) {
            unsafe {
                let v = ((self.color as u16) << 8) | (b' ' as u16);
                for i in 0..(WIDTH * HEIGHT) {
                    core::ptr::write_volatile(VGA_BUFFER.add(i), v);
                }
            }
            self.x = 0;
            self.y = 0;
        }

        pub fn put(&mut self, c: char) {
            if c == '\n' {
                self.newline();
                return;
            }
            if c == '\x08' {
                // Backspace: move cursor back and clear character
                if self.x > 0 {
                    self.x -= 1;
                } else if self.y > 0 {
                    self.y -= 1;
                    self.x = WIDTH - 1;
                }
                unsafe {
                    let off = self.y * WIDTH + self.x;
                    let v = ((self.color as u16) << 8) | (b' ' as u16);
                    core::ptr::write_volatile(VGA_BUFFER.add(off), v);
                }
                return;
            }
            if self.x >= WIDTH {
                self.newline();
            }
            unsafe {
                let off = self.y * WIDTH + self.x;
                let v = ((self.color as u16) << 8) | (c as u16);
                core::ptr::write_volatile(VGA_BUFFER.add(off), v);
            }
            self.x += 1;
        }

        pub fn write(&mut self, s: &str) {
            for c in s.chars() {
                self.put(c);
            }
        }

        fn newline(&mut self) {
            self.x = 0;
            if self.y < HEIGHT - 1 {
                self.y += 1;
            } else {
                self.scroll();
            }
        }

        fn scroll(&mut self) {
            unsafe {
                for row in 0..(HEIGHT - 1) {
                    for col in 0..WIDTH {
                        let src = (row + 1) * WIDTH + col;
                        let dst = row * WIDTH + col;
                        let v = core::ptr::read_volatile(VGA_BUFFER.add(src));
                        core::ptr::write_volatile(VGA_BUFFER.add(dst), v);
                    }
                }
                let v = ((self.color as u16) << 8) | (b' ' as u16);
                for col in 0..WIDTH {
                    core::ptr::write_volatile(VGA_BUFFER.add((HEIGHT - 1) * WIDTH + col), v);
                }
            }
        }
    }
}

pub fn init() {
    unsafe {
        SCREEN.clear();
    }
}

pub fn print(s: &str) {
    unsafe {
        SCREEN.write(s);
    }
}

pub static mut SCREEN: vga::Screen = vga::Screen::new();

pub fn clear() {
    unsafe {
        SCREEN.clear();
    }
}
