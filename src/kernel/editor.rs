//! Nano-like line editor for the ANKH shell.

use crate::kernel::vfs::VFS_INSTANCE;

pub struct Editor {
    pub lines: [[u8; 80]; 64],
    pub line_count: usize,
    pub cursor_x: usize,
    pub cursor_y: usize,
    pub modified: bool,
    pub filename: [u8; 64],
    pub filename_len: usize,
    pub scroll_offset: usize,
}

impl Editor {
    pub fn new() -> Self {
        Editor {
            lines: [[0u8; 80]; 64],
            line_count: 1,
            cursor_x: 0,
            cursor_y: 0,
            modified: false,
            filename: [0u8; 64],
            filename_len: 0,
            scroll_offset: 0,
        }
    }

    pub fn open_file(&mut self, name: &str) {
        let nb = name.as_bytes();
        let copy_len = nb.len().min(63);
        self.filename[..copy_len].copy_from_slice(&nb[..copy_len]);
        self.filename_len = copy_len;
        self.line_count = 1;
        self.cursor_x = 0;
        self.cursor_y = 0;
        self.modified = false;
        for line in self.lines.iter_mut() {
            *line = [0u8; 80];
        }
        // Try to read file content from VFS
        // SAFETY: VFS_INSTANCE is a static mut accessed from a single-threaded kernel
        if let Some(inode) = unsafe { VFS_INSTANCE.stat(name) } {
            if let Some((start, end)) = unsafe { VFS_INSTANCE.read(inode.inode_num) } {
                let data = unsafe { VFS_INSTANCE.data_ptr(inode.inode_num) };
                let file_len = end - start;
                // SAFETY: data is a valid pointer into the ramfs static buffer
                let slice = unsafe {
                    core::slice::from_raw_parts(data.add(start), file_len)
                };
                self.parse_content(slice, file_len);
            }
        }
    }

    fn parse_content(&mut self, data: &[u8], len: usize) {
        self.line_count = 0;
        let mut line_start = 0;
        for i in 0..len {
            if data[i] == b'\n' || i == len - 1 {
                let line_end = if data[i] == b'\n' { i } else { i + 1 };
                let line_len = (line_end - line_start).min(79);
                if self.line_count < 64 {
                    self.lines[self.line_count][..line_len]
                        .copy_from_slice(&data[line_start..line_start + line_len]);
                    self.line_count += 1;
                }
                line_start = line_end + 1;
            }
        }
        if self.line_count == 0 {
            self.line_count = 1;
        }
    }

    pub fn insert_char(&mut self, ch: u8) {
        if ch == b'\n' {
            if self.line_count < 64 {
                for i in (self.cursor_y + 1..self.line_count).rev() {
                    self.lines[i + 1] = self.lines[i];
                }
                self.line_count += 1;
                self.lines[self.cursor_y + 1] = [0u8; 80];
                self.cursor_y += 1;
                self.cursor_x = 0;
            }
        } else {
            let line = &mut self.lines[self.cursor_y];
            if self.cursor_x < 79 {
                for i in (self.cursor_x..79).rev() {
                    line[i + 1] = line[i];
                }
                line[self.cursor_x] = ch;
                self.cursor_x += 1;
            }
        }
        self.modified = true;
    }

    pub fn delete_char(&mut self) {
        if self.cursor_x > 0 {
            let line = &mut self.lines[self.cursor_y];
            for i in self.cursor_x..79 {
                line[i - 1] = line[i];
            }
            line[79] = 0;
            self.cursor_x -= 1;
            self.modified = true;
        } else if self.cursor_y > 0 {
            let prev_len = self.lines[self.cursor_y - 1]
                .iter()
                .position(|&b| b == 0)
                .unwrap_or(80);
            let cur_len = self.lines[self.cursor_y]
                .iter()
                .position(|&b| b == 0)
                .unwrap_or(80);
            if prev_len + cur_len <= 80 {
                for i in 0..cur_len {
                    self.lines[self.cursor_y - 1][prev_len + i] = self.lines[self.cursor_y][i];
                }
                for i in (self.cursor_y..self.line_count - 1).rev() {
                    self.lines[i] = self.lines[i + 1];
                }
                self.line_count -= 1;
                self.lines[self.line_count] = [0u8; 80];
                self.cursor_y -= 1;
                self.cursor_x = prev_len;
                self.modified = true;
            }
        }
    }

    pub fn move_cursor(&mut self, dx: i32, dy: i32) {
        let new_y = (self.cursor_y as i32 + dy).max(0).min((self.line_count - 1) as i32) as usize;
        let max_x = self.lines[new_y]
            .iter()
            .position(|&b| b == 0)
            .unwrap_or(80);
        self.cursor_y = new_y;
        self.cursor_x = (self.cursor_x as i32 + dx)
            .max(0)
            .min(max_x as i32) as usize;
    }

    /// Return the number of lines
    pub fn num_lines(&self) -> usize {
        self.line_count
    }

    /// Get a line's content as bytes and its length
    pub fn get_line(&self, idx: usize) -> (&[u8; 80], usize) {
        if idx < self.line_count {
            let len = self.lines[idx].iter().position(|&b| b == 0).unwrap_or(80);
            (&self.lines[idx], len)
        } else {
            (&self.lines[0], 0)
        }
    }

    /// Check if line idx is the current cursor line
    pub fn is_cursor_line(&self, idx: usize) -> bool {
        idx == self.cursor_y
    }
}
