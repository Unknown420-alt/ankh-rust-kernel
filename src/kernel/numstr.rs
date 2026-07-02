/// Reentrant number-to-string conversion using a caller-provided buffer.
/// Replaces the non-reentrant static-mut pattern used throughout the kernel.
pub struct NumStr {
    buf: [u8; 24],
    len: usize,
}

impl NumStr {
    pub const fn new() -> Self {
        NumStr { buf: [0u8; 24], len: 0 }
    }

    pub fn from_u64(val: u64, buf: &mut Self) -> &str {
        if val == 0 {
            buf.buf[0] = b'0';
            buf.len = 1;
            return unsafe { core::str::from_utf8_unchecked(&buf.buf[..1]) };
        }
        let mut tmp = [0u8; 20];
        let mut count = 0;
        let mut v = val;
        while v > 0 {
            tmp[count] = b'0' + (v % 10) as u8;
            count += 1;
            v /= 10;
        }
        for i in 0..count {
            buf.buf[i] = tmp[count - 1 - i];
        }
        buf.len = count;
        unsafe { core::str::from_utf8_unchecked(&buf.buf[..count]) }
    }

    pub fn from_u64_hex(val: u64, buf: &mut Self) -> &str {
        if val == 0 {
            buf.buf[0] = b'0';
            buf.len = 1;
            return unsafe { core::str::from_utf8_unchecked(&buf.buf[..1]) };
        }
        let hex = b"0123456789abcdef";
        let mut tmp = [0u8; 16];
        let mut count = 0;
        let mut v = val;
        while v > 0 {
            tmp[count] = hex[(v & 0xF) as usize];
            count += 1;
            v >>= 4;
        }
        for i in 0..count {
            buf.buf[i] = tmp[count - 1 - i];
        }
        buf.len = count;
        unsafe { core::str::from_utf8_unchecked(&buf.buf[..count]) }
    }

    pub fn as_str(&self) -> &str {
        unsafe { core::str::from_utf8_unchecked(&self.buf[..self.len]) }
    }
}
