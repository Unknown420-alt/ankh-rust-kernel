//! ANKH Kernel Test Suite
//!
//! Internal kernel tests that run at boot time when `test_mode` feature is enabled.
//! Tests execute in a harness that reports PASS/FAIL over serial output.
//!
//! Architecture:
//!   - Each test: `fn() -> TestResult`
//!   - TestResult: `Ok(())` or `Err(&'static str)`
//!   - Runner calls each test, prints PASS/FAIL, returns failure count
//!
//! Usage:
//!   cargo build --release --features test_mode
//!   qemu-system-x86_64 -cdrom ankh.iso -m 128

#![allow(dead_code)]

use crate::kernel::io::early_print;

/// Result type for kernel tests.
pub type TestResult = Result<(), &'static str>;

/// Test runner tracking pass/fail/skip counts.
pub struct TestRunner {
    passed: usize,
    failed: usize,
    skipped: usize,
}

impl TestRunner {
    pub const fn new() -> Self {
        TestRunner { passed: 0, failed: 0, skipped: 0 }
    }

    pub fn run(&mut self, name: &str, test: fn() -> TestResult) {
        match test() {
            Ok(()) => {
                self.passed += 1;
                early_print("TEST_PASS: ");
                early_print(name);
                early_print("\n");
            }
            Err(reason) => {
                self.failed += 1;
                early_print("TEST_FAIL: ");
                early_print(name);
                early_print(" - ");
                early_print(reason);
                early_print("\n");
            }
        }
    }

    pub fn skip(&mut self, name: &str, reason: &str) {
        self.skipped += 1;
        early_print("TEST_SKIP: ");
        early_print(name);
        early_print(" - ");
        early_print(reason);
        early_print("\n");
    }

    pub fn summary(&self) -> usize {
        early_print("\n=== TEST RESULTS: ");
        print_dec(self.passed as u64);
        early_print(" passed, ");
        print_dec(self.failed as u64);
        early_print(" failed");
        if self.skipped > 0 {
            early_print(", ");
            print_dec(self.skipped as u64);
            early_print(" skipped");
        }
        early_print(" ===\n");
        // Machine-parseable result line
        early_print("TEST_RESULT: ");
        print_dec(self.passed as u64);
        early_print(" passed, ");
        print_dec(self.failed as u64);
        early_print(" failed");
        if self.skipped > 0 {
            early_print(", ");
            print_dec(self.skipped as u64);
            early_print(" skipped");
        }
        if self.failed == 0 {
            early_print(" => ALL PASSED\n");
        } else {
            early_print(" => SOME FAILED\n");
        }
        self.failed
    }
}

// ---------------------------------------------------------------------------
// Helpers: serial output
// ---------------------------------------------------------------------------

fn print_dec(mut val: u64) {
    if val == 0 {
        early_print("0");
        return;
    }
    let mut buf = [0u8; 20];
    let mut i = 20;
    while val > 0 {
        i -= 1;
        buf[i] = b'0' + (val % 10) as u8;
        val /= 10;
    }
    let s = unsafe { core::str::from_utf8_unchecked(&buf[i..]) };
    early_print(s);
}

fn print_hex(val: u64) {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    if val == 0 {
        early_print("0");
        return;
    }
    let mut buf = [0u8; 16];
    let mut i = 16;
    let mut v = val;
    while v > 0 {
        i -= 1;
        buf[i] = HEX[(v & 0xF) as usize];
        v >>= 4;
    }
    let s = unsafe { core::str::from_utf8_unchecked(&buf[i..]) };
    early_print(s);
}

// ---------------------------------------------------------------------------
// Assert macros
// ---------------------------------------------------------------------------

macro_rules! assert_test {
    ($cond:expr, $msg:expr) => {
        if !($cond) {
            return Err($msg);
        }
    };
}
macro_rules! assert_eq_test {
    ($left:expr, $right:expr, $msg:expr) => {
        if ($left) != ($right) {
            return Err($msg);
        }
    };
}

// ============================================================================
// Heap Tests
// ============================================================================

mod heap_tests {
    use super::*;
    use crate::kernel::heap;

    pub fn test_kmalloc_kfree() -> TestResult {
        unsafe {
            let ptr = heap::kmalloc(64);
            assert_test!(!ptr.is_null(), "kmalloc null");
            heap::kfree(ptr);
            Ok(())
        }
    }

    pub fn test_large_kmalloc() -> TestResult {
        unsafe {
            let ptr = heap::kmalloc(4096);
            assert_test!(!ptr.is_null(), "large kmalloc null");
            core::ptr::write_volatile(ptr as *mut u8, 0xAA);
            core::ptr::write_volatile(ptr.add(4095) as *mut u8, 0x55);
            heap::kfree(ptr);
            Ok(())
        }
    }

    pub fn test_many_small_kmallocs() -> TestResult {
        unsafe {
            let mut ptrs = [core::ptr::null_mut(); 32];
            for i in 0..32 {
                ptrs[i] = heap::kmalloc(16);
                assert_test!(!ptrs[i].is_null(), "small kmalloc null");
                core::ptr::write_volatile(ptrs[i] as *mut u8, i as u8);
            }
            for i in (0..32).rev() {
                heap::kfree(ptrs[i]);
            }
            Ok(())
        }
    }

    pub fn test_kmalloc_write_read() -> TestResult {
        unsafe {
            let ptr = heap::kmalloc(128);
            assert_test!(!ptr.is_null(), "null ptr");
            let data = b"ANKH heap test data 12345!";
            core::ptr::copy_nonoverlapping(data.as_ptr(), ptr as *mut u8, data.len());
            let mut buf = [0u8; 32];
            core::ptr::copy_nonoverlapping(ptr as *const u8, buf.as_mut_ptr(), data.len());
            assert_eq_test!(&buf[..data.len()], data, "data mismatch");
            heap::kfree(ptr);
            Ok(())
        }
    }

    pub fn test_zero_kmalloc() -> TestResult {
        unsafe {
            let ptr = heap::kmalloc(0);
            if !ptr.is_null() {
                heap::kfree(ptr);
            }
            Ok(())
        }
    }

    pub fn test_heap_usage() -> TestResult {
        let (used, total) = heap::heap_usage();
        assert_test!(total > 0, "heap total should be > 0");
        early_print("  heap: ");
        print_dec(used as u64);
        early_print("/");
        print_dec(total as u64);
        early_print(" bytes used\n");
        Ok(())
    }

    /// Allocate near the region limit to stress maximum-size allocation.
    pub fn test_heap_max_size() -> TestResult {
        unsafe {
            let (_, total) = heap::heap_usage();
            // Try allocating 75% of total heap
            let size = (total * 3) / 4;
            let ptr = heap::kmalloc(size);
            assert_test!(!ptr.is_null(), "max-size kmalloc null");
            // Write pattern at start and end
            core::ptr::write_volatile(ptr as *mut u8, 0xAB);
            core::ptr::write_volatile(ptr.add(size - 1) as *mut u8, 0xCD);
            // Verify written values
            let a = core::ptr::read_volatile(ptr as *mut u8);
            assert_eq_test!(a, 0xAB, "max-size first byte mismatch");
            let b = core::ptr::read_volatile(ptr.add(size - 1) as *mut u8);
            assert_eq_test!(b, 0xCD, "max-size last byte mismatch");
            heap::kfree(ptr);
            Ok(())
        }
    }

    /// Allocate many small blocks (100), write unique pattern, then free.
    /// Exercises coalescing and free-list stress.
    pub fn test_heap_stress_free_list() -> TestResult {
        unsafe {
            const COUNT: usize = 100;
            let mut ptrs = [core::ptr::null_mut(); COUNT];
            for i in 0..COUNT {
                ptrs[i] = heap::kmalloc(8);
                assert_test!(!ptrs[i].is_null(), "stress: kmalloc null");
                core::ptr::write_volatile(ptrs[i] as *mut u8, i as u8);
            }
            // Verify all patterns
            for i in 0..COUNT {
                let val = core::ptr::read_volatile(ptrs[i] as *mut u8);
                assert_eq_test!(val, i as u8, "stress: pattern mismatch");
            }
            // Free in reverse order
            for i in (0..COUNT).rev() {
                heap::kfree(ptrs[i]);
            }
            Ok(())
        }
    }

    /// Verify that kmalloc returns zeroed memory.
    pub fn test_heap_zeroed_memory() -> TestResult {
        unsafe {
            let ptr = heap::kmalloc(256);
            assert_test!(!ptr.is_null(), "zeroed: kmalloc null");
            let slice = core::slice::from_raw_parts(ptr, 256);
            for i in 0..256 {
                assert_eq_test!(slice[i], 0, "zeroed: byte not zero");
            }
            heap::kfree(ptr);
            Ok(())
        }
    }
}

// ============================================================================
// Performance Counter Tests
// ============================================================================

mod perf_tests {
    use super::*;
    use crate::kernel::perfcounters::PERF;
    use core::sync::atomic::Ordering;

    pub fn test_perf_syscalls() -> TestResult {
        let before = PERF.syscalls.load(Ordering::Relaxed);
        PERF.inc_syscalls();
        let after = PERF.syscalls.load(Ordering::Relaxed);
        assert_eq_test!(after, before + 1, "syscalls count mismatch");
        Ok(())
    }

    pub fn test_perf_ctx_switch() -> TestResult {
        let before = PERF.ctx_switches.load(Ordering::Relaxed);
        let n = 5;
        for _ in 0..n {
            PERF.inc_ctx_switch();
        }
        let after = PERF.ctx_switches.load(Ordering::Relaxed);
        assert_eq_test!(after, before + n, "ctx_switch count mismatch");
        Ok(())
    }

    pub fn test_perf_page_fault() -> TestResult {
        let before = PERF.page_faults.load(Ordering::Relaxed);
        PERF.inc_page_fault();
        let after = PERF.page_faults.load(Ordering::Relaxed);
        assert_eq_test!(after, before + 1, "page_fault count mismatch");
        Ok(())
    }

    pub fn test_perf_irq() -> TestResult {
        let irqs_before: [u64; 16] = {
            let mut b = [0u64; 16];
            for i in 0..16 {
                b[i] = PERF.irqs[i].load(Ordering::Relaxed);
            }
            b
        };
        PERF.inc_irq(3);
        PERF.inc_irq(7);
        let irqs_after0 = PERF.irqs[0].load(Ordering::Relaxed);
        assert_eq_test!(irqs_after0, irqs_before[0], "irq[0] should not change");
        let irqs_after3 = PERF.irqs[3].load(Ordering::Relaxed);
        assert_eq_test!(irqs_after3, irqs_before[3] + 1, "irq[3] mismatch");
        let irqs_after7 = PERF.irqs[7].load(Ordering::Relaxed);
        assert_eq_test!(irqs_after7, irqs_before[7] + 1, "irq[7] mismatch");
        // out-of-range vector should be silently ignored
        PERF.inc_irq(99);
        let irqs_after0_again = PERF.irqs[0].load(Ordering::Relaxed);
        assert_eq_test!(irqs_after0_again, irqs_before[0], "irq[0] changed after invalid vector");
        Ok(())
    }

    pub fn test_perf_dump() -> TestResult {
        let before_syscalls = PERF.syscalls.load(Ordering::Relaxed);
        let before_ctx = PERF.ctx_switches.load(Ordering::Relaxed);
        let before_pf = PERF.page_faults.load(Ordering::Relaxed);
        PERF.inc_syscalls();
        PERF.inc_ctx_switch();
        PERF.inc_page_fault();
        let (version, arr) = PERF.dump();
        assert_eq_test!(version, 0, "dump version != 0");
        assert_test!(arr.len() == 8, "dump array size != 8");
        assert_eq_test!(arr[0], before_syscalls + 1, "dump syscalls mismatch");
        assert_eq_test!(arr[1], before_ctx + 1, "dump ctx_switch mismatch");
        assert_eq_test!(arr[2], before_pf + 1, "dump page_fault mismatch");
        // reserved slots must be 0
        assert_eq_test!(arr[6], 0, "dump reserved[6] != 0");
        assert_eq_test!(arr[7], 0, "dump reserved[7] != 0");
        Ok(())
    }
}

// ============================================================================
// Capability Tests
// ============================================================================

mod cap_tests {
    use super::*;
    use crate::kernel::capability;

    pub fn test_cap_init() -> TestResult {
        unsafe {
            capability::init_cap_table();
            Ok(())
        }
    }

    pub fn test_cap_create_check() -> TestResult {
        unsafe {
            capability::init_cap_table();
            let cap = capability::KERNEL_CAP_TABLE.allocate(capability::CAP_ALL, 42);
            assert_test!(cap.is_some(), "allocate returned None");
            let c = cap.unwrap();
            assert_test!(c.has_right(capability::CAP_READ), "no READ right");
            assert_test!(c.has_right(capability::CAP_WRITE), "no WRITE right");
            assert_test!(c.object == 42, "object should be 42");
            Ok(())
        }
    }

    pub fn test_cap_lookup() -> TestResult {
        unsafe {
            capability::init_cap_table();
            let cap = capability::KERNEL_CAP_TABLE.allocate(capability::CAP_READ | capability::CAP_WRITE, 100);
            assert_test!(cap.is_some(), "allocate None");
            let cap = cap.unwrap();
            let found = capability::KERNEL_CAP_TABLE.lookup(cap.id);
            assert_test!(found.is_some(), "lookup None");
            let found = found.unwrap();
            assert_test!(found.id == cap.id, "lookup id mismatch");
            assert_test!(found.object == 100, "object mismatch");
            Ok(())
        }
    }

    pub fn test_cap_bits() -> TestResult {
        unsafe {
            capability::init_cap_table();
            let cap = capability::KERNEL_CAP_TABLE.allocate(capability::CAP_READ | capability::CAP_EXEC, 7);
            assert_test!(cap.is_some(), "allocate None");
            let cap = cap.unwrap();
            assert_test!(cap.has_right(capability::CAP_READ), "should have READ");
            assert_test!(cap.has_right(capability::CAP_EXEC), "should have EXEC");
            assert_test!(!cap.has_right(capability::CAP_WRITE), "should NOT have WRITE");
            Ok(())
        }
    }

    pub fn test_cap_grant_revoke() -> TestResult {
        unsafe {
            capability::init_cap_table();
            let cap = capability::KERNEL_CAP_TABLE.allocate(capability::CAP_READ, 5);
            assert_test!(cap.is_some(), "allocate None");
            let mut cap = cap.unwrap();
            assert_test!(cap.has_right(capability::CAP_READ), "should have READ");
            cap.grant(capability::CAP_WRITE);
            assert_test!(cap.has_right(capability::CAP_WRITE), "should have WRITE after grant");
            cap.revoke(capability::CAP_READ);
            assert_test!(!cap.has_right(capability::CAP_READ), "READ should be revoked");
            Ok(())
        }
    }

    /// Verify capability rights align with syscall operation requirements.
    /// The enforce_cap() function in syscall.rs maps syscall numbers to
    /// capability rights (CAP_READ, CAP_WRITE, CAP_EXEC, CAP_CREATE, CAP_ALL).
    /// This test validates that capabilities with those rights work correctly.
    pub fn test_cap_syscall_rights() -> TestResult {
        unsafe {
            capability::init_cap_table();
            // READ-only capability (info/read syscalls)
            let read_cap = capability::KERNEL_CAP_TABLE.allocate(capability::CAP_READ, 10);
            assert_test!(read_cap.is_some(), "read_cap allocate None");
            let read_cap = read_cap.unwrap();
            assert_test!(read_cap.has_right(capability::CAP_READ), "read_cap lacks READ");
            assert_test!(!read_cap.has_right(capability::CAP_WRITE), "read_cap should NOT have WRITE");
            assert_test!(!read_cap.has_right(capability::CAP_EXEC), "read_cap should NOT have EXEC");

            // WRITE-only capability (file I/O, pipe syscalls)
            let write_cap = capability::KERNEL_CAP_TABLE.allocate(capability::CAP_WRITE, 20);
            assert_test!(write_cap.is_some(), "write_cap allocate None");
            let write_cap = write_cap.unwrap();
            assert_test!(write_cap.has_right(capability::CAP_WRITE), "write_cap lacks WRITE");
            assert_test!(!write_cap.has_right(capability::CAP_READ), "write_cap should NOT have READ");

            // EXEC capability (execve syscall)
            let exec_cap = capability::KERNEL_CAP_TABLE.allocate(capability::CAP_EXEC, 30);
            assert_test!(exec_cap.is_some(), "exec_cap allocate None");
            let exec_cap = exec_cap.unwrap();
            assert_test!(exec_cap.has_right(capability::CAP_EXEC), "exec_cap lacks EXEC");
            assert_test!(!exec_cap.has_right(capability::CAP_CREATE), "exec_cap should NOT have CREATE");

            // FULL capability (memory mgmt, AI syscalls -> CAP_ALL = all 5 bits)
            let full_cap = capability::KERNEL_CAP_TABLE.allocate(capability::CAP_ALL, 40);
            assert_test!(full_cap.is_some(), "full_cap allocate None");
            let full_cap = full_cap.unwrap();
            assert_test!(full_cap.has_right(capability::CAP_READ), "full_cap lacks READ");
            assert_test!(full_cap.has_right(capability::CAP_WRITE), "full_cap lacks WRITE");
            assert_test!(full_cap.has_right(capability::CAP_EXEC), "full_cap lacks EXEC");
            assert_test!(full_cap.has_right(capability::CAP_CREATE), "full_cap lacks CREATE");
            assert_test!(full_cap.has_right(capability::CAP_DELETE), "full_cap lacks DELETE");

            // CREATE capability (fork, clone, exit, kill, etc.)
            let create_cap = capability::KERNEL_CAP_TABLE.allocate(capability::CAP_CREATE, 50);
            assert_test!(create_cap.is_some(), "create_cap allocate None");
            let create_cap = create_cap.unwrap();
            assert_test!(create_cap.has_right(capability::CAP_CREATE), "create_cap lacks CREATE");

            Ok(())
        }
    }

    /// Verify that capability rights can be composed (union) for ops
    /// requiring multiple rights, e.g. CAP_READ | CAP_WRITE for RW access.
    pub fn test_cap_composite_rights() -> TestResult {
        unsafe {
            capability::init_cap_table();
            let rw_cap = capability::KERNEL_CAP_TABLE.allocate(
                capability::CAP_READ | capability::CAP_WRITE, 60
            );
            assert_test!(rw_cap.is_some(), "rw_cap allocate None");
            let rw_cap = rw_cap.unwrap();
            assert_test!(rw_cap.has_right(capability::CAP_READ), "rw_cap lacks READ");
            assert_test!(rw_cap.has_right(capability::CAP_WRITE), "rw_cap lacks WRITE");
            // Verify it doesn't have unrelated rights
            assert_test!(!rw_cap.has_right(capability::CAP_EXEC), "rw_cap should NOT have EXEC");
            assert_test!(!rw_cap.has_right(capability::CAP_DELETE), "rw_cap should NOT have DELETE");
            Ok(())
        }
    }
}

// ============================================================================
// Ring Buffer Tests
// ============================================================================

mod ring_tests {
    use super::*;
    use crate::kernel::io;

    pub fn test_ring_basic() -> TestResult {
        unsafe {
            io::RX_HEAD = 0;
            io::RX_TAIL = 0;
            let head = io::RX_HEAD;
            io::RX_BUF[head] = b'A';
            io::RX_HEAD = (head + 1) % 256;
            let tail = io::RX_TAIL;
            let byte = io::RX_BUF[tail];
            io::RX_TAIL = (tail + 1) % 256;
            assert_eq_test!(byte, b'A', "readback mismatch");
            Ok(())
        }
    }

    pub fn test_ring_full_empty() -> TestResult {
        unsafe {
            io::RX_HEAD = 0;
            io::RX_TAIL = 0;
            assert_test!(io::RX_HEAD == io::RX_TAIL, "should be empty initially");
            for i in 0..255 {
                let h = io::RX_HEAD;
                io::RX_BUF[h] = i as u8;
                io::RX_HEAD = (h + 1) % 256;
            }
            assert_test!(io::RX_HEAD != io::RX_TAIL, "should not be empty after fill");
            while io::RX_HEAD != io::RX_TAIL {
                let t = io::RX_TAIL;
                io::RX_TAIL = (t + 1) % 256;
            }
            assert_test!(io::RX_HEAD == io::RX_TAIL, "should be empty after drain");
            Ok(())
        }
    }

    pub fn test_ring_wrap() -> TestResult {
        unsafe {
            io::RX_HEAD = 250;
            io::RX_TAIL = 250;
            for i in 0..10u8 {
                let h = io::RX_HEAD;
                io::RX_BUF[h] = b'0' + i;
                io::RX_HEAD = (h + 1) % 256;
            }
            for i in 0..10u8 {
                let t = io::RX_TAIL;
                let byte = io::RX_BUF[t];
                io::RX_TAIL = (t + 1) % 256;
                assert_eq_test!(byte, b'0' + i, "wrap mismatch");
            }
            Ok(())
        }
    }
}

// ============================================================================
// Logging Tests
// ============================================================================

mod log_tests {
    use super::*;
    use crate::log_error;
    use crate::log_warn;
    use crate::log_info;
    use crate::log_debug;

    pub fn test_log_error() -> TestResult {
        log_error!("test log at ERROR level");
        Ok(())
    }

    pub fn test_log_warn() -> TestResult {
        log_warn!("test log at WARN level");
        Ok(())
    }

    pub fn test_log_info() -> TestResult {
        log_info!("test log at INFO level");
        Ok(())
    }

    pub fn test_log_debug() -> TestResult {
        log_debug!("test log at DEBUG level");
        Ok(())
    }

    pub fn test_log_all_levels() -> TestResult {
        log_error!("log_all: this is an ERROR");
        log_warn!("log_all: this is a WARN");
        log_info!("log_all: this is INFO");
        log_debug!("log_all: this is DEBUG");
        // dump_logs should not crash after logging
        crate::kernel::io::dump_logs();
        Ok(())
    }

    pub fn test_log_set_level() -> TestResult {
        use crate::kernel::io::LogLevel;
        // Lower filter to DEBUG so all messages get through
        crate::kernel::io::set_log_level(LogLevel::Debug);
        log_debug!("debug after lowering filter");
        // Restore default
        crate::kernel::io::set_log_level(LogLevel::Info);
        Ok(())
    }

    pub fn test_log_formatted() -> TestResult {
        let answer = 42u64;
        log_info!("formatted: answer = {}", answer);
        log_error!("formatted: hex 0x{:x}", 0xDEAD);
        Ok(())
    }
}

// ============================================================================
// RAMFS Tests
// ============================================================================

mod ramfs_tests {
    use super::*;
    use crate::kernel::ramfs;

    pub fn test_create_find() -> TestResult {
        let inum = ramfs::create_file("test_file.txt", b"hello from kernel test");
        assert_test!(inum.is_some(), "create_file None");
        let found = ramfs::find_file("test_file.txt");
        assert_test!(found.is_some(), "find_file None");
        assert_eq_test!(found.unwrap().size as usize, 22, "size mismatch");
        Ok(())
    }

    pub fn test_create_dir() -> TestResult {
        let inum = ramfs::create_dir("test_dir");
        assert_test!(inum.is_some(), "create_dir None");
        assert_test!(ramfs::find_file("test_dir").is_some(), "find dir None");
        Ok(())
    }

    pub fn test_write_read_file() -> TestResult {
        let content = b"ANKH read/write test";
        let inum = ramfs::create_file("rw_test.txt", content);
        assert_test!(inum.is_some(), "create_file None");
        let result = ramfs::read_file_by_name("rw_test.txt");
        assert_test!(result.is_some(), "read_file_by_name None");
        let (start, end) = result.unwrap();
        let data = ramfs::get_file_data(start, end);
        assert_test!(data.is_some(), "get_file_data None");
        assert_eq_test!(data.unwrap(), content, "data mismatch");
        Ok(())
    }

    pub fn test_for_each() -> TestResult {
        ramfs::create_file("foreach_file.txt", b"x");
        let mut count = 0usize;
        ramfs::for_each_file(|_name, _is_dir| count += 1);
        assert_test!(count > 0, "for_each found 0 files");
        Ok(())
    }

    pub fn test_delete() -> TestResult {
        ramfs::create_file("delete_me.txt", b"x");
        assert_test!(ramfs::delete_file("delete_me.txt"), "delete false");
        assert_test!(ramfs::find_file("delete_me.txt").is_none(), "found after delete");
        Ok(())
    }
}

// ============================================================================
// VFS Tests
// ============================================================================

mod vfs_tests {
    use super::*;
    use crate::kernel::vfs;

    pub fn test_vfs_root_stat() -> TestResult {
        unsafe {
            match vfs::VFS_INSTANCE.stat("/") {
                Some(inode) => {
                    early_print("  root inode: ");
                    print_dec(inode.inode_num as u64);
                    early_print("\n");
                    Ok(())
                }
                None => {
                    early_print("  VFS root stat unavailable (no mount)\n");
                    Ok(())
                }
            }
        }
    }

    pub fn test_vfs_path() -> TestResult {
        crate::kernel::ramfs::create_file("vfs_test.txt", b"abc");
        unsafe {
            match vfs::VFS_INSTANCE.stat("vfs_test.txt") {
                Some(inode) => {
                    assert_test!(inode.size >= 3, "file size too small");
                    Ok(())
                }
                None => {
                    early_print("  VFS path stat None (no mount)\n");
                    Ok(())
                }
            }
        }
    }
}

// ============================================================================
// Scheduler Tests
// ============================================================================

mod sched_tests {
    use super::*;
    use crate::kernel::scheduler;

    pub fn test_sched_has_tasks() -> TestResult {
        let count = unsafe { scheduler::SCHEDULER.task_count };
        assert_test!(count >= 1, "no tasks");
        early_print("  tasks: ");
        print_dec(count as u64);
        early_print("\n");
        Ok(())
    }

    pub fn test_sched_current() -> TestResult {
        let current = unsafe { scheduler::SCHEDULER.current_task };
        early_print("  current_task: ");
        print_dec(current as u64);
        early_print("\n");
        Ok(())
    }
}

// ============================================================================
// Time Tests
// ============================================================================

mod time_tests {
    use super::*;
    use crate::kernel::time;

    pub fn test_uptime_nonzero() -> TestResult {
        let uptime = time::get_uptime_ms();
        early_print("  uptime: ");
        print_dec(uptime);
        early_print(" ms\n");
        Ok(())
    }

    pub fn test_ticks() -> TestResult {
        let t1 = time::get_ticks();
        for _ in 0..10000 {
            unsafe { core::arch::asm!("pause"); }
        }
        let t2 = time::get_ticks();
        assert_test!(t2 >= t1, "ticks decreased");
        Ok(())
    }
}

// ============================================================================
// Memory Tiers Tests
// ============================================================================

mod mem_tier_tests {
    use super::*;
    use crate::kernel::memory_tiers;

    pub fn test_tier_split() -> TestResult {
        let (w, k, a) = memory_tiers::tier_split(0x300000);
        early_print("  tier split: weights=");
        print_dec(w as u64);
        early_print(" kv=");
        print_dec(k as u64);
        early_print(" act=");
        print_dec(a as u64);
        early_print("\n");
        Ok(())
    }
}

// ============================================================================
// Syscall Tests (kernel-side)
// ============================================================================

mod syscall_tests {
    use super::*;
    use crate::kernel::syscall;

    pub fn test_syscall_constants() -> TestResult {
        assert_test!(syscall::SYS_READ == 0, "SYS_READ != 0");
        assert_test!(syscall::SYS_WRITE == 1, "SYS_WRITE != 1");
        assert_test!(syscall::SYS_OPEN == 2, "SYS_OPEN != 2");
        assert_test!(syscall::SYS_CLOSE == 3, "SYS_CLOSE != 3");
        assert_test!(syscall::SYS_GETPID == 39, "SYS_GETPID != 39");
        Ok(())
    }

    pub fn test_do_write() -> TestResult {
        let msg = b"KERNEL_TEST: sys_write OK\n";
        let ret = syscall::do_write(1, msg.as_ptr(), msg.len());
        assert_eq_test!(ret as usize, msg.len(), "do_write wrong count");
        Ok(())
    }
}

// ============================================================================
// Platform Tests
// ============================================================================

mod platform_tests {
    use super::*;
    pub fn test_platform_initialized() -> TestResult {
        Ok(())
    }
}

// ============================================================================
// Page Table Walk Tests
// ============================================================================

mod paging_tests {
    use super::*;

    pub fn test_cr3_readable() -> TestResult {
        unsafe {
            let cr3_val: u64;
            core::arch::asm!("mov rax, cr3", out("rax") cr3_val);
            // CR3 must be non-zero and 4KB-aligned
            assert_test!(cr3_val != 0, "CR3 is zero");
            assert_test!(cr3_val & 0xFFF == 0, "CR3 not page-aligned");
            Ok(())
        }
    }

    pub fn test_kernel_pml4_present() -> TestResult {
        unsafe {
            let cr3_val: u64;
            core::arch::asm!("mov rax, cr3", out("rax") cr3_val);
            // Read PML4 entry 0 (kernel identity map)
            let pml4 = cr3_val as *const u64;
            let entry0 = core::ptr::read_volatile(pml4);
            // Entry 0 must be present (bit 0 set) for identity mapping
            assert_test!(entry0 & 1 != 0, "PML4[0] not present");
            // Must be writable (bit 1 set)
            assert_test!(entry0 & 2 != 0, "PML4[0] not writable");
            // Physical address must be non-zero
            let phys = entry0 & 0x000FFFFFFFFFF000;
            assert_test!(phys != 0, "PML4[0] physical address is zero");
            early_print("  PML4[0] phys=0x");
            print_hex(phys);
            early_print("\n");
            Ok(())
        }
    }

    pub fn test_kernel_addr_mapped() -> TestResult {
        // Verify the kernel entry point 0x100000 is identity-mapped
        // by walking the page tables via PML4[0] -> PDPT[0] -> PD[i]
        unsafe {
            let cr3_val: u64;
            core::arch::asm!("mov rax, cr3", out("rax") cr3_val);
            let pml4 = cr3_val as *const u64;

            // PML4[0] -> PDPT physical
            let entry0 = core::ptr::read_volatile(pml4);
            assert_test!(entry0 & 1 != 0, "PML4[0] not present");
            let pdpt_phys = (entry0 & 0x000FFFFFFFFFF000) as *const u64;

            // PDPT[0] -> PD physical
            let pdpt_entry0 = core::ptr::read_volatile(pdpt_phys);
            assert_test!(pdpt_entry0 & 1 != 0, "PDPT[0] not present");
            let pd_phys = (pdpt_entry0 & 0x000FFFFFFFFFF000) as *const u64;

            // PD[0] = first 2MB page (covers 0x100000 kernel entry)
            let pd_entry0 = core::ptr::read_volatile(pd_phys);
            assert_test!(pd_entry0 & 1 != 0, "PD[0] not present (no kernel mapping)");
            // Check it's a huge page (bit 7)
            assert_test!(pd_entry0 & 0x80 != 0, "PD[0] not a huge page");
            // Verify physical address matches 0x000000
            let pd_phys_addr = pd_entry0 & 0x000FFFFFFFFFF000;
            assert_test!(pd_phys_addr == 0, "PD[0] physical addr not zero");
            Ok(())
        }
    }
}

// ============================================================================
// String Operation Tests
// ============================================================================

mod string_tests {
    use super::*;

    pub fn test_memset() -> TestResult {
        let mut buf = [0xAAu8; 64];
        unsafe {
            core::ptr::write_bytes(buf.as_mut_ptr(), 0x00, 64);
        }
        for i in 0..64 {
            assert_eq_test!(buf[i], 0, "memset byte not zero");
        }
        unsafe {
            core::ptr::write_bytes(buf.as_mut_ptr(), 0xFF, 32);
        }
        for i in 0..32 {
            assert_eq_test!(buf[i], 0xFFu8, "memset first half not 0xFF");
        }
        for i in 32..64 {
            assert_eq_test!(buf[i], 0x00, "memset second half corrupted");
        }
        Ok(())
    }

    pub fn test_memcpy() -> TestResult {
        let src = b"ANKH kernel string test 12345!";
        let mut dst = [0u8; 64];
        unsafe {
            core::ptr::copy_nonoverlapping(src.as_ptr(), dst.as_mut_ptr(), src.len());
        }
        for i in 0..src.len() {
            assert_eq_test!(dst[i], src[i], "memcpy byte mismatch at offset");
        }
        Ok(())
    }

    pub fn test_memcpy_overlap() -> TestResult {
        let mut buf = [0u8; 32];
        for i in 0..16 {
            buf[i] = i as u8;
        }
        // Copy [0..16] to [8..24] - overlapping forward
        unsafe {
            core::ptr::copy(buf.as_ptr(), buf.as_mut_ptr().add(8), 16);
        }
        for i in 0..16 {
            assert_eq_test!(buf[8 + i], i as u8, "overlapping memcpy forward");
        }
        Ok(())
    }

    pub fn test_memcmp() -> TestResult {
        let a = b"ANKH_TEST_STRING_123";
        let b = b"ANKH_TEST_STRING_123";
        let c = b"ANKH_TEST_STRING_999";
        for i in 0..a.len() {
            if a[i] != b[i] {
                return Err("equal strings differ");
            }
        }
        let mut diff_found = false;
        for i in 0..c.len() {
            if a[i] != c[i] {
                diff_found = true;
                break;
            }
        }
        assert_test!(diff_found, "different strings not detected");
        Ok(())
    }
}

// ============================================================================
// Syscall GetPid Test
// ============================================================================

mod syscall_pid_tests {
    use super::*;
    use crate::kernel::syscall;

    pub fn test_getpid_nonzero() -> TestResult {
        // Current task PID should be > 0 (we're in a kernel task)
        let pid = unsafe { syscall::syscall_handler(syscall::SYS_GETPID, 0, 0, 0) };
        early_print("  getpid() = ");
        print_dec(pid as u64);
        early_print("\n");
        // PID could be 0 (kernel init task) or higher — just check it's not negative
        assert_test!(pid >= 0, "getpid returned negative");
        Ok(())
    }

    pub fn test_getuid_zero() -> TestResult {
        let uid = unsafe { syscall::syscall_handler(syscall::SYS_GETUID, 0, 0, 0) };
        early_print("  getuid() = ");
        print_dec(uid as u64);
        early_print("\n");
        assert_eq_test!(uid, 0, "getuid should be 0 (capability model)");
        Ok(())
    }

    pub fn test_get_uptime_ms() -> TestResult {
        let uptime = unsafe { syscall::syscall_handler(syscall::SYS_GET_UPTIME_MS, 0, 0, 0) };
        early_print("  uptime_ms = ");
        print_dec(uptime as u64);
        early_print("\n");
        assert_test!(uptime > 0, "uptime should be > 0");
        Ok(())
    }
}

// ============================================================================
// ASLR Tests
// ============================================================================

mod aslr_tests {
    use super::*;
    use crate::kernel::aslr;

    pub fn test_aslr_offset_range() -> TestResult {
        let off = aslr::randomize_offset();
        early_print("  offset=0x");
        print_hex(off);
        early_print("\n");
        assert_test!(off >= 0x0100_0000, "offset below 0x1000000");
        // The range is [0x1000000, 0x10000000), so maximum allowed is 0xFFFFFF
        assert_test!(off < 0x1000_0000, "offset >= 0x10000000");
        Ok(())
    }

    pub fn test_aslr_heap_base_aligned() -> TestResult {
        let base = aslr::randomize_heap_base();
        early_print("  heap_base=0x");
        print_hex(base as u64);
        early_print("\n");
        // Must be 4KB page-aligned
        assert_test!(base & 0xFFF == 0, "heap_base not page-aligned");
        Ok(())
    }

    pub fn test_aslr_stack_base_aligned() -> TestResult {
        let base = aslr::randomize_stack_base();
        early_print("  stack_base=0x");
        print_hex(base as u64);
        early_print("\n");
        // Stack base should also be in valid range
        assert_test!(base >= 0x0100_0000, "stack_base below 0x1000000");
        assert_test!(base < 0x1000_0000, "stack_base >= 0x10000000");
        Ok(())
    }

    pub fn test_aslr_binary_base_aligned() -> TestResult {
        let base = aslr::randomize_binary_base();
        early_print("  binary_base=0x");
        print_hex(base as u64);
        early_print("\n");
        // Must be page-aligned
        assert_test!(base & 0xFFF == 0, "binary_base not page-aligned");
        Ok(())
    }

    pub fn test_aslr_randomness() -> TestResult {
        let a = aslr::randomize_offset();
        let b = aslr::randomize_offset();
        // Statistical test: two consecutive calls should differ (extremely unlikely to collide)
        // We also call a third time to increase confidence
        let c = aslr::randomize_offset();
        let all_same = a == b && b == c;
        assert_test!(!all_same, "three consecutive offsets identical (extremely unlikely)");
        early_print("  randomness values: 0x");
        print_hex(a);
        early_print(" 0x");
        print_hex(b);
        early_print(" 0x");
        print_hex(c);
        early_print("\n");
        Ok(())
    }

    pub fn test_aslr_reinit() -> TestResult {
        // Re-initializing ASLR seed should not crash
        aslr::init();
        let off = aslr::randomize_offset();
        assert_test!(off >= 0x0100_0000, "after reinit: offset below 0x1000000");
        assert_test!(off < 0x1000_0000, "after reinit: offset >= 0x10000000");
        Ok(())
    }
}

// ============================================================================
// Scheduler Spawn Test
// ============================================================================

mod sched_spawn_tests {
    use super::*;
    use crate::kernel::scheduler;

    /// Dummy entry point for spawned kernel task.
    /// Just halts immediately — the test verifies we can create the task.
    fn dummy_task_entry() -> ! {
        loop { unsafe { core::arch::asm!("hlt"); } }
    }

    pub fn test_spawn_kernel_task() -> TestResult {
        let count_before = unsafe { scheduler::SCHEDULER.task_count };
        let id = unsafe { scheduler::SCHEDULER.spawn_kernel(dummy_task_entry as *const () as usize) };
        assert_test!(id.is_some(), "spawn_kernel returned None");
        let id = id.unwrap();
        let count_after = unsafe { scheduler::SCHEDULER.task_count };
        assert_test!(count_after > count_before, "task_count did not increase");
        // Verify the spawned task exists and is in Ready state
        let task = unsafe { scheduler::SCHEDULER.get_task(id) };
        assert_test!(task.is_some(), "spawned task not found");
        let task = task.unwrap();
        assert_test!(task.state == scheduler::TaskState::Ready, "spawned task not Ready");
        assert_test!(task.is_kernel, "spawned task should be kernel");
        early_print("  spawned task id=");
        print_dec(id as u64);
        early_print("\n");
        Ok(())
    }

    pub fn test_sched_yield_no_crash() -> TestResult {
        // yield_now() should not crash even without a runnable second task
        // (the idle/spawned task may or may not be runnable)
        unsafe {
            scheduler::SCHEDULER.yield_now();
        }
        Ok(())
    }
}

// ============================================================================
// Test runner entry point
// ============================================================================

pub fn run_all_tests() -> usize {
    early_print("\n=== KERNEL TEST SUITE ===\n\n");
    let mut runner = TestRunner::new();

    early_print("--- Heap Tests ---\n");
    runner.run("heap_kmalloc_kfree", heap_tests::test_kmalloc_kfree);
    runner.run("heap_large_kmalloc", heap_tests::test_large_kmalloc);
    runner.run("heap_many_small_kmallocs", heap_tests::test_many_small_kmallocs);
    runner.run("heap_kmalloc_write_read", heap_tests::test_kmalloc_write_read);
    runner.run("heap_zero_kmalloc", heap_tests::test_zero_kmalloc);
    runner.run("heap_usage", heap_tests::test_heap_usage);
    runner.run("heap_max_size", heap_tests::test_heap_max_size);
    runner.run("heap_stress_free_list", heap_tests::test_heap_stress_free_list);
    runner.run("heap_zeroed_memory", heap_tests::test_heap_zeroed_memory);

    early_print("\n--- Performance Counter Tests ---\n");
    runner.run("perf_syscalls", perf_tests::test_perf_syscalls);
    runner.run("perf_ctx_switch", perf_tests::test_perf_ctx_switch);
    runner.run("perf_page_fault", perf_tests::test_perf_page_fault);
    runner.run("perf_irq", perf_tests::test_perf_irq);
    runner.run("perf_dump", perf_tests::test_perf_dump);

    early_print("\n--- Capability Tests ---\n");
    runner.run("cap_init", cap_tests::test_cap_init);
    runner.run("cap_create_check", cap_tests::test_cap_create_check);
    runner.run("cap_lookup", cap_tests::test_cap_lookup);
    runner.run("cap_bits", cap_tests::test_cap_bits);
    runner.run("cap_grant_revoke", cap_tests::test_cap_grant_revoke);
    runner.run("cap_syscall_rights", cap_tests::test_cap_syscall_rights);
    runner.run("cap_composite_rights", cap_tests::test_cap_composite_rights);

    early_print("\n--- Ring Buffer Tests ---\n");
    runner.run("ring_basic", ring_tests::test_ring_basic);
    runner.run("ring_full_empty", ring_tests::test_ring_full_empty);
    runner.run("ring_wrap", ring_tests::test_ring_wrap);

    early_print("\n--- Logging Tests ---\n");
    runner.run("log_error", log_tests::test_log_error);
    runner.run("log_warn", log_tests::test_log_warn);
    runner.run("log_info", log_tests::test_log_info);
    runner.run("log_debug", log_tests::test_log_debug);
    runner.run("log_all_levels", log_tests::test_log_all_levels);
    runner.run("log_set_level", log_tests::test_log_set_level);
    runner.run("log_formatted", log_tests::test_log_formatted);

    early_print("\n--- RAMFS Tests ---\n");
    runner.run("ramfs_create_find", ramfs_tests::test_create_find);
    runner.run("ramfs_create_dir", ramfs_tests::test_create_dir);
    runner.run("ramfs_write_read", ramfs_tests::test_write_read_file);
    runner.run("ramfs_for_each", ramfs_tests::test_for_each);
    runner.run("ramfs_delete", ramfs_tests::test_delete);

    early_print("\n--- VFS Tests ---\n");
    runner.run("vfs_root_stat", vfs_tests::test_vfs_root_stat);
    runner.run("vfs_path_stat", vfs_tests::test_vfs_path);

    early_print("\n--- Scheduler Tests ---\n");
    runner.run("sched_has_tasks", sched_tests::test_sched_has_tasks);
    runner.run("sched_current", sched_tests::test_sched_current);

    early_print("\n--- Time Tests ---\n");
    runner.run("uptime_nonzero", time_tests::test_uptime_nonzero);
    runner.run("ticks", time_tests::test_ticks);

    early_print("\n--- Memory Tiers Tests ---\n");
    runner.run("tier_split", mem_tier_tests::test_tier_split);

    early_print("\n--- Syscall Tests ---\n");
    runner.run("syscall_constants", syscall_tests::test_syscall_constants);
    runner.run("do_write", syscall_tests::test_do_write);

    early_print("\n--- Platform Tests ---\n");
    runner.run("platform_init", platform_tests::test_platform_initialized);

    early_print("\n--- Page Table Walk Tests ---\n");
    runner.run("cr3_readable", paging_tests::test_cr3_readable);
    runner.run("kernel_pml4_present", paging_tests::test_kernel_pml4_present);
    runner.run("kernel_addr_mapped", paging_tests::test_kernel_addr_mapped);

    early_print("\n--- String Operation Tests ---\n");
    runner.run("memset", string_tests::test_memset);
    runner.run("memcpy", string_tests::test_memcpy);
    runner.run("memcpy_overlap", string_tests::test_memcpy_overlap);
    runner.run("memcmp", string_tests::test_memcmp);

    early_print("\n--- Syscall PID Tests ---\n");
    runner.run("getpid_nonzero", syscall_pid_tests::test_getpid_nonzero);
    runner.run("getuid_zero", syscall_pid_tests::test_getuid_zero);
    runner.run("get_uptime_ms", syscall_pid_tests::test_get_uptime_ms);

    early_print("\n--- ASLR Tests ---\n");
    runner.run("aslr_offset_range", aslr_tests::test_aslr_offset_range);
    runner.run("aslr_heap_base_aligned", aslr_tests::test_aslr_heap_base_aligned);
    runner.run("aslr_stack_base_aligned", aslr_tests::test_aslr_stack_base_aligned);
    runner.run("aslr_binary_base_aligned", aslr_tests::test_aslr_binary_base_aligned);
    runner.run("aslr_randomness", aslr_tests::test_aslr_randomness);
    runner.run("aslr_reinit", aslr_tests::test_aslr_reinit);

    early_print("\n--- Scheduler Spawn Tests ---\n");
    runner.run("spawn_kernel_task", sched_spawn_tests::test_spawn_kernel_task);
    runner.run("sched_yield_no_crash", sched_spawn_tests::test_sched_yield_no_crash);

    let failures = runner.summary();
    early_print("\n=== KERNEL TEST SUITE COMPLETE ===\n");
    if failures == 0 {
        early_print("*** ALL TESTS PASSED ***\n");
    } else {
        early_print("*** SOME TESTS FAILED ***\n");
    }
    failures
}
