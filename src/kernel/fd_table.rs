pub const MAX_FDS: usize = 256;

#[derive(Debug, Clone, Copy)]
pub struct FileDesc {
    pub inode: u32,
    pub offset: u64,
    pub flags: u32,
    pub is_tty: bool,
    pub is_pipe: bool,
    pub pipe_read: usize,
    pub pipe_write: usize,
}

#[derive(Debug, Clone, Copy)]
pub struct FdTable {
    pub fds: [Option<FileDesc>; MAX_FDS],
}

impl FdTable {
    pub const fn new() -> Self {
        FdTable { fds: [None; MAX_FDS] }
    }
    pub fn dup(&self) -> Self { *self }
    pub fn close_all(&mut self) { for i in 0..MAX_FDS { self.fds[i] = None; } }
    pub fn alloc(&mut self, desc: FileDesc) -> Option<usize> {
        for i in 0..MAX_FDS { if self.fds[i].is_none() { self.fds[i] = Some(desc); return Some(i); } }
        None
    }
    pub fn get(&self, fd: usize) -> Option<&FileDesc> { if fd < MAX_FDS { self.fds[fd].as_ref() } else { None } }
    pub fn get_mut(&mut self, fd: usize) -> Option<&mut FileDesc> { if fd < MAX_FDS { self.fds[fd].as_mut() } else { None } }
    pub fn close(&mut self, fd: usize) { if fd < MAX_FDS { self.fds[fd] = None; } }
}