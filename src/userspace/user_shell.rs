//! Minimal user-mode shell for ring 3 demonstration.
//!
//! This is a tiny shell compiled as raw x86_64 machine code.
//! It runs entirely in user mode and uses the SYSCALL instruction
//! for all kernel interactions.

/// SYS_WRITE = 1, SYS_READ = 0, SYS_EXIT = 60
const SYS_READ: u64 = 0;
const SYS_WRITE: u64 = 1;
const SYS_OPEN: u64 = 2;
const SYS_CLOSE: u64 = 3;
const SYS_STAT: u64 = 4;
const SYS_MKDIR: u64 = 83;
const SYS_UNLINK: u64 = 87;
const SYS_GETDENTS: u64 = 217;

/// User-mode shell machine code blob.
/// This shell: prints prompt, reads a line, handles help/echo/ls/cat/exit.
///
/// Written in x86_64 assembly, hand-assembled into bytes.
/// Uses only SYSCALL for all I/O — no kernel access.
pub fn get_user_shell_blob() -> &'static [u8] {
    // The shell loop in pseudocode:
    // loop:
    //   write(prompt)
    //   read(line)
    //   if line == "help\n": write(help_text)
    //   elif line starts with "echo ": write(rest)
    //   elif line == "exit\n": exit(0)
    //   elif line == "ls\n": open(dir), getdents, print entries
    //   elif line == "clear\n": write("\x1b[2J\x1b[H")
    //   elif line == "ps\n": write(ps_text)
    //   else: write("unknown\n")
    //   goto loop

    &SHELL_CODE
}

// Hand-assembled x86_64 user shell.
// We use the `linker.ld` approach: assemble from a .S file.
// For now, we provide a Rust-compiled version using inline asm.
//
// The actual implementation uses a simple approach:
// We compile a tiny Rust program that uses naked functions
// to generate the shell code.

use core::arch::asm;

/// Generate user shell code at runtime.
/// Returns (code_ptr, code_len).
pub fn create_user_shell() -> (usize, usize) {
    // We can't easily create position-independent code in Rust no_std.
    // Instead, use a static assembly blob.
    let blob = get_user_shell_blob();
    (blob.as_ptr() as usize, blob.len())
}

// The shell machine code is assembled from a .S file.
// For now, provide a minimal shell that handles basic commands.
//
// This blob is linked at a fixed virtual address (0x400000) by the linker,
// so it must be position-independent or mapped at the right address.

// Actually, since we're loading this into user pages at a fixed address,
// we need to ensure the code is position-independent. All calls use
// relative addressing or we jump to absolute addresses.

// The shell binary - compiled from user_shell.S via build.rs
extern "C" {
    fn user_shell_start();
    fn user_shell_end();
}

pub fn user_shell_addr() -> usize {
    unsafe { user_shell_start as usize }
}

pub fn user_shell_size() -> usize {
    unsafe { (user_shell_end as usize) - (user_shell_start as usize) }
}

// Minimal shell in Rust using inline asm for syscall
// This gets compiled to a position-independent binary
#[no_mangle]
pub extern "C" fn user_shell_main() -> ! {
    let prompt = b"/ $ \0";
    let help_text = b"Commands: help, echo, ls, cat, ps, clear, exit\n\0";
    let unknown = b"Unknown command\n\0";

    // Buffer for reading input
    let mut line_buf = [0u8; 256];

    loop {
        // Print prompt
        unsafe {
            syscall_write(1, prompt.as_ptr(), 4);
        }

        // Read a line
        let n = unsafe {
            syscall_read(0, line_buf.as_mut_ptr(), 255)
        };

        if n <= 0 {
            continue;
        }

        // Trim newline
        let len = n as usize;
        let line = &line_buf[..len];
        let trimmed = if line.len() > 0 && line[line.len()-1] == b'\n' {
            &line[..line.len()-1]
        } else {
            line
        };

        // Handle commands
        match trimmed {
            b"help" => unsafe {
                syscall_write(1, help_text.as_ptr(), 46);
            },
            b"exit" | b"quit" => unsafe {
                syscall_exit(0);
            },
            b"clear" => unsafe {
                // ANSI escape: clear screen + cursor home
                let clear = b"\x1b[2J\x1b[H\0";
                syscall_write(1, clear.as_ptr(), 7);
            },
            b"ls" => unsafe {
                let ls_msg = b"[ring3] ls: use kernel shell for full ls\n\0";
                syscall_write(1, ls_msg.as_ptr(), 43);
            },
            b"cat" => unsafe {
                let cat_msg = b"[ring3] cat: use kernel shell for file access\n\0";
                syscall_write(1, cat_msg.as_ptr(), 47);
            },
            b"ps" => unsafe {
                let ps_msg = b"[ring3] ps: use kernel shell for process list\n\0";
                syscall_write(1, ps_msg.as_ptr(), 46);
            },
            _ => {
                // Check for "echo ..." prefix
                if trimmed.starts_with(b"echo ") {
                    let msg = &trimmed[5..];
                    unsafe {
                        syscall_write(1, msg.as_ptr(), msg.len());
                        syscall_write(1, b"\n\0".as_ptr(), 1);
                    }
                } else if !trimmed.is_empty() {
                    unsafe {
                        syscall_write(1, unknown.as_ptr(), 16);
                    }
                }
            }
        }
    }
}

// Raw syscall wrappers using inline assembly
#[inline(always)]
unsafe fn syscall_read(fd: u64, buf: *mut u8, count: u64) -> i64 {
    let ret: i64;
    asm!(
        "syscall",
        inlateout("rax") SYS_READ => ret,
        in("rdi") fd,
        in("rsi") buf,
        in("rdx") count,
        lateout("rcx") _,
        lateout("r11") _,
    );
    ret
}

#[inline(always)]
unsafe fn syscall_write(fd: u64, buf: *const u8, count: u64) -> i64 {
    let ret: i64;
    asm!(
        "syscall",
        inlateout("rax") SYS_WRITE => ret,
        in("rdi") fd,
        in("rsi") buf,
        in("rdx") count,
        lateout("rcx") _,
        lateout("r11") _,
    );
    ret
}

#[inline(always)]
unsafe fn syscall_exit(code: i32) -> ! {
    asm!(
        "syscall",
        in("rax") 60u64,
        in("rdi") code,
        options(noreturn)
    );
}
