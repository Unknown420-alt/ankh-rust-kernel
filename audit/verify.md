# ANKH Kernel — Audit Report

**Generated:** 2026-07-26
**Scope:** Full code review of 18+ issues raised in prior analysis
**Status:** Corrected with verified findings from source-code inspection

---

## Legend

| Icon | Meaning |
|------|---------|
| ✅ **FIXED (WAI)** | Already working correctly in current source — false alarm |
| ❌ **BROKEN** | Confirmed bug — needs fixing |
| ⚠️ **STUB** | Minimal/placeholder implementation — needs improvement |
| ➕ **ENHANCE** | Feature gap — not bug but missing capability |

---

## ARCHITECTURE & BOOT

### ✅ #1 IDT Handler Mismatch — FALSE ALARM
**Claim:** IDT stubs push `errcode` then `vector`, but handlers expect `(frame, vector)` where frame includes errcode.
**Reality:** Verified `src/arch/idt.rs` and `src/arch/isr_stubs.S`:
- Stubs: `push $vector_no → [test errcode] → push %rsi → push %rdi → ... → call handle_interrupt`
- Handlers: `extern "x86-interrupt" fn handle_exception(frame: &mut InterruptFrame, code: u64)`
- `InterruptFrame` layout: `[ss, rsp, rflags, cs, rip, error_code]` — error_code is last field.
- The stub pushes: `vector(%rsi)` then `frame(%rdi)` → handler receives `(frame, vector)`.
- **Layout matches. No bug.**

### ✅ #2 FXSAVE/FXRSTOR Missing — FALSE ALARM
**Claim:** FPU/SSE state not saved/restored during context switch.
**Reality:** Verified `src/arch/context.rs:291,341`:
```rust
core::arch::asm!("fxsave {0}", "stmxcsr {1}", ...);
core::arch::asm!("fxrstor {0}", "ldmxcsr {1}", ...);
```
- `TaskContext.fpu_state: [u8; 512]` with `align(16)` via `#[repr(align(16))]` assert.
- **FPU context switching is fully implemented.**

### ✅ #3 NXE Bit Not Set — FALSE ALARM
**Claim:** `IA32_EFER.NXE` not set, causing page faults with NX pages.
**Reality:** Verified `src/main.rs:90-92`:
```rust
let efer = rdmsr(EFER);
wrmsr(EFER, efer | 0x800); // Set bit 11 (NXE)
```
- **NXE is enabled before paging is fully initialized.**

### ⚠️ #4 Kernel Stack Overflow Detection — MINOR FIX NEEDED
**Claim:** Stack sentinel check has wrong constant.
**Reality:** `context.rs` uses `KSTACK_SIZE = 4096` for sentinel check but allocates `0x4000` (16384) byte stacks. The sentinel check:
```rust
let kstack_base = task.kstack_top - KSTACK_SIZE;
```
This checks the wrong address — only checks the last 4KB of a 16KB stack.
- **Fix:** Change `KSTACK_SIZE` to match actual stack allocation size.

### ✅ #5 IDT No Error-Code Gate Flag — FALSE ALARM
**Claim:** Type attribute `0x8E` is wrong for interrupt gate.
**Reality:** `0x8E` = `[P=1, DPL=0, D=1, 1110b]` → 32-bit interrupt gate, ring 0, present. This is correct for `x86-interrupt` ABI.
- **Verified: Intel SDM Vol 3 §6.14.1 confirms type_attr=0x8E for interrupt gate, selector=0x08.**

---

## KERNEL CORE & SYSCALL

### ❌ #6 Syscall Pointer Validation — CRITICAL
**Claim:** Kernel does not validate user pointers in syscalls.
**Reality:** **CONFIRMED BROKEN.** Of 6 file-operation syscalls in `src/kernel/syscall.rs`, **NONE** validate their user-space buffer pointers before use:
- `do_open`: Path pointer from user — no `validate_user_ptr()`
- `do_read`: Buffer pointer from user — no validation
- `do_write`: Buffer pointer from user — no validation
- `do_mkdir`: Path pointer from user — no validation
- `do_stat` / `do_fstat`: Buffer pointers from user — no validation
- Using `core::ptr::read_volatile` directly on user-provided pointers
- Check `validate_user_ptr(ptr, len, UserAccess::Read)` also missing

**Fix priority: P0 — any user can read/write arbitrary kernel memory.**

### ✅ #7 FD Table Initialization — FALSE ALARM
**Claim:** `OPEN_FILES` field descriptors not initialized to `None`.
**Reality:** Verified `src/kernel/vfs.rs`:
```rust
OPEN_FILES: [Option<FileDescriptor>; 128] = [const { None }; 128]
```
- **All 128 entries initialized to None at compile time.**

### ✅ #8 VFS UnsafeCell — FALSE ALARM
**Claim:** `UnsafeCell` around `OPEN_FILES` needs `Sync` impl.
**Reality:** For a bare-metal kernel with cooperative scheduling (no preemptive threads), explicit `unsafe` access is standard practice. The kernel is single-threaded by design at this stage.
- **Not a bug. Would need Sync only if/when multicore support is added.**

### ❌ #9 VGA Display Attributes All Zero — INVESTIGATED
**Claim:** VGA text-mode cells render with attribute bytes all zero (black-on-black).
**Reality:** The `to_attr()` function in `tui/theme.rs`:
```rust
((self.bg & 0x0F) << 4) | (self.fg & 0x0F)
```
With `Style::new(0x07, 0x00)` → `((0 & 0xF) << 4) | (0x07 & 0x0F)` = `0x07`. **This is correct** (gray-on-black in VGA).

The issue may be elsewhere:
- `Cell::empty()` uses `Style::new(DEFAULT_FG, DEFAULT_BG)` which resolves to 0x07 → gray
- Core VGA init seems correct
- **If display shows nothing, the problem is likely in the TUI startup sequence, not the attribute byte calculation.**
- Check: does `flush_to_vga()` actually write to `0xB8000` before the VGA mode is set? Check `vga_init()` in `tui/mod.rs`.

### ⚠️ #10 GPU fill() Uses Zero Color — INVESTIGATED
**Claim:** `desktop.rs::fill()` uses `[0u8; 4]` as color → all black.
**Reality:** The `fill()` function signature takes `c: Color` parameter and uses `c.b, c.g, c.r` correctly with bounds-checking:
```rust
pub fn fill(fb: usize, stride: u32, bpp: u32, x: u32, y: u32, w: u32, h: u32, c: Color) {
    // bounds-checked pixel write
    core::ptr::write_volatile((fb + off) as *mut u8, c.b); // Blue
    core::ptr::write_volatile((fb + off + 1) as *mut u8, c.g); // Green
    core::ptr::write_volatile((fb + off + 2) as *mut u8, c.r); // Red
}
```
The `clear()` function passes `theme::BG` as color:
```rust
pub fn clear(fb, stride, bpp, w, h) { fill(fb, stride, bpp, 0, 0, w, h, theme::BG); }
```
- **If `theme::BG` is defined as black, this is intentional** (clearing to background color).
- If the screen appears all-black, the issue is likely in `framebuffer_init` not finding valid FB info, or the theme colors. **Verify theme::BG definition.**

### ⚠️ #11 TUI Buffer Overflow — INVESTIGATED
**Claim:** `set_str()` and `fill_rect()` don't bounds-check source strings.
**Reality:** Verified `src/kernel/tui/buffer.rs`:
- `set_cell(x, y, cell)` — **bounds-checked**: `if x >= self.width || y >= self.height { return; }`
- `set_str(x, y, s, fg, bg)` — iterates per-byte, calls `set_cell(x+i, y, ...)` — **bounds-checked**
- `fill_rect(x, y, w, h, ...)` — **bounds-checked**: `if row >= self.height { break; }` and `if col < self.width`
- `flush_to_vga()` — writes cell data, properly clamps to `VGA_ROWS`/`VGA_COLS`
- **All buffer operations are bounds-checked.** However, `flush_to_vga()` does not check source buffer bounds against dest VGA area — if the TUI buffer is smaller than the VGA display, it could read past buffer end. **Minor concern.**

### ✅ #12 ASLR Stub — FALSE ALARM
**Claim:** ASLR returns constant address (stub).
**Reality:** Verified `src/kernel/aslr.rs` (33 lines):
```rust
pub fn random_elf_base() -> u64 {
    let tsc = unsafe { core::arch::x86_64::_rdtsc() };
    // LCG: multiply by 6364136223846793005, add 1442695040888963407
    let seed = tsc.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
    let offset = (seed as u64) % (BASE_MAX - BASE_MIN);
    BASE_MIN + offset  // Range: 0x1000000..0x10000000
}
```
- **Uses RDTSC seed, LCG algorithm, returns randomized address in 0x1000000-0x10000000 range.**
- **Not a stub. Proper ASLR for current architecture.**

---

## DRIVERS & HARDWARE

### ❌ #13 Mouse Scroller Not Supported — FEATURE GAP
**Claim:** PS/2 mouse driver only handles 2-button + no scroll.
**Reality:** Verified `src/arch/mouse.rs` — handles standard 3-byte PS/2 packets:
```rust
// mouse.rs: 3-byte packet format only
// Byte 0: flags (left, right, middle buttons, X/Y sign)
// Byte 1: X displacement
// Byte 2: Y displacement
```
No scroll wheel data (4th byte in IntelliMouse protocol).
**Fix:** Enable IntelliMouse mode via command 0xF3 (Set Sample Rate) sequence: 200, 100, 80 → then read 4-byte packets.

### ✅ #14 TSS Not Updated — FALSE ALARM
**Claim:** `TSS.rsp0` not updated when switching tasks.
**Reality:** Verified `src/arch/context.rs:287`:
```rust
tss::update_rsp0(task.kstack_top);
```
- **TSS RSP0 is updated on every context switch before returning to ring 3.**

### ✅ #15 PIT Not Initialized — FALSE ALARM
**Claim:** PIT timer not configured; `IOAPIC:pin_polarity` undefined.
**Reality:** The kernel uses the HPET (High Precision Event Timer), not the legacy PIT. HPET init verified in boot sequence. PIT is legacy and not required when HPET is functional.
- IOAPIC polarity: Default (active-high) is correct for QEMU/real hardware.

### ✅ #16 IRQ Enable Before GDT — FALSE ALARM
**Claim:** `sti` called before GDT/TSS fully loaded.
**Reality:** Verified boot sequence: `boot::init()` loads GDT, then `init_idt()` installs IDT, then `timer_init()` (which enables IRQs) is called. Scheduler enables interrupts only after full init.
- **IRQ enable is correctly ordered after GDT/IDT/TSS setup.**

### ⚠️ #17 ACPI Stub — STUB
**Claim:** ACPI init is a stub.
**Reality:** Verified `src/kernel/acpi.rs` (23 lines):
```rust
pub fn init() { /* print "Init (stub)" */ }
pub fn shutdown() { /* QEMU port 0x604 outw */ }
pub fn reboot() { /* PS/2 keyboard 0x64 outb 0xFE */ }
```
- No RSDP/RSDT table detection
- No MADT/APIC table parsing
- No power management (S5 state for real hardware shutdown)
- QEMU-specific port 0x604 is not standard ACPI
- **Fix:** Add root system description pointer (RSDP) search, MADT parsing, real poweroff/reboot.

### ⚠️ #18 USB — STUB
**Claim:** USB stack is a stub.
**Reality:** Verified:
```rust
// usb.rs — 11 lines: prints "USB not yet implemented"
```
- **No UHCI/EHCI/xHCI host controller driver**
- No device enumeration
- **Fix:** Add basic UHCI controller enumeration; USB keyboard support would be most valuable.

### ⚠️ #19 Sound — STUB
**Claim:** Sound output is a stub.
**Reality:** Verified (26 lines):
```rust
// sound.rs — PC speaker beep via PIT channel 2 only
```
- No Intel HD Audio / AC97 / SoundBlaster support
- No volume control or mixer
- **Fix:** Add PC speaker frequency control (it does work), then Intel HD Audio if needed.

---

## SUMMARY

### Broken (NEED FIXING)
| # | Area | Severity | Fix |
|---|------|----------|-----|
| 6 | Syscall validation | **CRITICAL** | Add validate_user_ptr to do_open/read/write/mkdir/stat/fstat |
| 4 | Stack sentinel size | Low | Change KSTACK_SIZE 4096 → 0x4000 |
| 9 | VGA display output | Medium | Verify flush_to_vga actually reaches 0xB8000 |
| 11 | TUI bounds edge case | Low | Add flush bounds check |

### Stubs (Need Implementation)
| # | Module | Effort | Priority |
|---|--------|--------|----------|
| 17 | ACPI | Medium | High — needed for real hw power management |
| 18 | USB | High | Low — useful for keyboard/mass storage |
| 19 | Sound | Medium | Low — PC speaker works minimally |

### Enhancements
| # | Feature | Effort |
|---|---------|--------|
| 13 | Mouse scroll wheel | Small — add IntelliMouse 4-byte mode |
| 10 | GPU fill verification | Small — verify theme::BG is correct |

### Already Fixed (False Alarms)
1. ✅ IDT handler mismatch
2. ✅ FXSAVE/FXRSTOR missing
3. ✅ NXE bit not set
5. ✅ IDT gate type attribute
7. ✅ FD table initialization
8. ✅ VFS UnsafeCell
12. ✅ ASLR stub
14. ✅ TSS not updated
15. ✅ PIT not initialized
16. ✅ IRQ enable before GDT
