//! Control Flow Integrity (CFI) infrastructure for the ANKH kernel.
//!
//! Provides:
//! - Retpoline support for Spectre v2 mitigation (indirect branch hardening)
//! - Checksum-based forward-edge CFI for driver function pointer dispatch
//! - Dual-cookie integrity verification for syscall dispatch
//!
//! All functions are `no_std` compatible with zero external dependencies.

use core::sync::atomic::{AtomicU64, Ordering};

// ─── CFI seed ─────────────────────────────────────────────────────

/// Seed value for all CFI checksums (ASCII `CFI_`).
const CFI_SEED: u64 = 0x4346495F;

// ─── Name-based checksum (const fn) ───────────────────────────────

/// Compute a DJB2-style hash of a string.
///
/// This is a `const fn` so it can be evaluated at compile time inside
/// macros, giving us a cheap integrity token bound to the logical
/// identity of a dispatch target.
///
/// DJB2 is chosen because it is simple, fast, and has acceptable
/// avalanche properties for this use case (not cryptographic).
#[inline]
pub const fn cfi_hash_name(name: &str) -> u64 {
    let bytes = name.as_bytes();
    let mut hash: u64 = CFI_SEED;
    let mut i = 0;
    while i < bytes.len() {
        hash = hash.wrapping_mul(33).wrapping_add(bytes[i] as u64);
        i += 1;
    }
    hash
}

/// Verify that a stored CFI checksum matches the recomputed hash of `name`.
///
/// Returns `true` when the checksum is valid (no corruption detected).
/// Intended to be called immediately before dispatching through a
/// function pointer.
#[inline(always)]
pub fn cfi_verify_hash(stored: u64, name: &str) -> bool {
    stored == cfi_hash_name(name)
}

// ─── Dual-cookie syscall dispatch CFI ─────────────────────────────

/// First CFI cookie — verifies syscall dispatch integrity.
static SYSCALL_CFI_COOKIE_A: AtomicU64 = AtomicU64::new(0);
/// Second CFI cookie (complementary relation) — cross-validation.
static SYSCALL_CFI_COOKIE_B: AtomicU64 = AtomicU64::new(0);

/// Magic constant stored in the syscall CFI cookies.
/// ASCII `AnkhSysC` — chosen to be recognisable in a memory dump.
const SYSCALL_CFI_MAGIC: u64 = 0x416E6B4853797343;

/// Initialise the dual syscall CFI cookies.
///
/// Must be called exactly once at boot, before any userspace syscall
/// can be dispatched.  Both cookies are set to related values so that
/// a single wild write cannot corrupt both in the required way.
pub fn syscall_cfi_init() {
    SYSCALL_CFI_COOKIE_A.store(SYSCALL_CFI_MAGIC, Ordering::Relaxed);
    SYSCALL_CFI_COOKIE_B.store(SYSCALL_CFI_MAGIC.wrapping_mul(3), Ordering::Relaxed);
}

/// Verify syscall dispatch integrity via dual-cookie comparison.
///
/// Returns `true` when both cookies are intact, meaning no memory
/// corruption has overwritten the dispatch gate.
///
/// The two cookies have a fixed mathematical relationship (`B = A * 3`),
/// so a single linear overwrite (e.g. a `memset` or `memcpy` storm)
/// would need to hit **both** locations with **exactly** the right
/// values to pass — probabilistically extremely unlikely.
#[inline(always)]
pub fn syscall_cfi_verify() -> bool {
    let a = SYSCALL_CFI_COOKIE_A.load(Ordering::Relaxed);
    let b = SYSCALL_CFI_COOKIE_B.load(Ordering::Relaxed);
    a == SYSCALL_CFI_MAGIC && b == SYSCALL_CFI_MAGIC.wrapping_mul(3)
}

// ─── __llvm_retpoline_external_thunk (if needed) ──────────────────
//
// When the LLVM target feature `+retpoline-external-thunk` is enabled,
// the compiler emits calls to `__llvm_retpoline_external_thunk` for
// every indirect branch.  The thunk must be provided by the binary.
//
// Since we currently enable the simpler `+retpoline` (which inlines
// the retpoline sequence), no thunk is required.  If you later switch
// to `+retpoline-external-thunk`, uncomment the block below.
//
// #[naked]
// #[no_mangle]
// pub unsafe extern "C" fn __llvm_retpoline_external_thunk() {
//     core::arch::asm!(
//         "call 1f",
//         "0:",
//         "pause",
//         "lfence",
//         "jmp 0b",
//         "1:",
//         "ret",
//         options(noreturn),
//     );
// }
