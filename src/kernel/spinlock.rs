//! Spinlock primitives for SMP synchronization.
//!
//! Provides `Spinlock` (busy-wait with `pause`) and `SpinlockIrqSafe`
//! (also disables/enables local interrupts) for bare-metal no_std use.

use core::sync::atomic::{AtomicBool, Ordering};

/// Spinlock — minimal busy-wait lock using `AtomicBool`.
///
/// # Example
/// ```
/// static LOCK: Spinlock = Spinlock::new();
/// LOCK.lock();
/// // critical section
/// LOCK.unlock();
/// ```
pub struct Spinlock {
    locked: AtomicBool,
}

impl Spinlock {
    /// Create a new unlocked spinlock.
    pub const fn new() -> Self {
        Spinlock {
            locked: AtomicBool::new(false),
        }
    }

    /// Acquire the spinlock, spinning with `pause` until available.
    #[inline(always)]
    pub fn lock(&self) {
        loop {
            // Test first (cheaper) before attempting the atomic swap
            if !self.locked.load(Ordering::Relaxed) {
                if !self.locked.swap(true, Ordering::Acquire) {
                    return;
                }
            }
            cpu_relax();
        }
    }

    /// Release the spinlock.
    #[inline(always)]
    pub fn unlock(&self) {
        self.locked.store(false, Ordering::Release);
    }

    /// Try to acquire the lock without spinning. Returns true on success.
    #[inline(always)]
    pub fn try_lock(&self) -> bool {
        if !self.locked.load(Ordering::Relaxed) {
            !self.locked.swap(true, Ordering::Acquire)
        } else {
            false
        }
    }

    /// Check if the lock is currently held.
    #[inline(always)]
    pub fn is_locked(&self) -> bool {
        self.locked.load(Ordering::Relaxed)
    }
}

/// Spinlock that also disables interrupts on the local CPU while held.
///
/// Interrupts are restored to their previous state on unlock.
/// This prevents deadlock where an ISR tries to acquire a lock held by
/// the interrupted context on the same CPU.
pub struct SpinlockIrqSafe {
    lock: Spinlock,
}

/// Guard returned by `SpinlockIrqSafe::lock()`.
/// Holds the lock AND the interrupt state; restores both on drop.
pub struct IrqSafeGuard<'a> {
    lock: &'a SpinlockIrqSafe,
    irq_state: IrqState,
}

enum IrqState {
    Enabled,
    Disabled,
}

impl SpinlockIrqSafe {
    pub const fn new() -> Self {
        SpinlockIrqSafe {
            lock: Spinlock::new(),
        }
    }

    /// Acquire the lock with interrupts disabled.
    /// Returns a guard that releases the lock AND restores interrupts on drop.
    pub fn lock(&self) -> IrqSafeGuard<'_> {
        let irq_state = if interrupts_enabled() {
            unsafe { core::arch::asm!("cli") };
            IrqState::Enabled
        } else {
            IrqState::Disabled
        };
        self.lock.lock();
        IrqSafeGuard {
            lock: self,
            irq_state,
        }
    }

    /// Try to acquire the lock. If successful, interrupts are disabled.
    /// Returns None if the lock is contended.
    pub fn try_lock(&self) -> Option<IrqSafeGuard<'_>> {
        let irq_state = if interrupts_enabled() {
            unsafe { core::arch::asm!("cli") };
            IrqState::Enabled
        } else {
            IrqState::Disabled
        };
        if self.lock.try_lock() {
            Some(IrqSafeGuard {
                lock: self,
                irq_state,
            })
        } else {
            // Restore interrupts if we disabled them
            if matches!(irq_state, IrqState::Enabled) {
                unsafe { core::arch::asm!("sti") };
            }
            None
        }
    }
}

impl Drop for IrqSafeGuard<'_> {
    fn drop(&mut self) {
        self.lock.lock.unlock();
        match self.irq_state {
            IrqState::Enabled => unsafe { core::arch::asm!("sti") },
            IrqState::Disabled => {}
        }
    }
}

/// Pause/yield CPU hint for spin-wait loops.
/// On hyper-threaded CPUs, this improves throughput. On bare metal, it
/// saves power and helps the CPU pipeline.
#[inline(always)]
pub fn cpu_relax() {
    unsafe { core::arch::asm!("pause", options(nostack, preserves_flags)) }
}

/// Check if interrupts are enabled by reading RFLAGS.IF.
#[inline]
fn interrupts_enabled() -> bool {
    let rflags: u64;
    unsafe {
        core::arch::asm!("pushfq; pop {}", out(reg) rflags, options(nostack));
    }
    (rflags & 0x200) != 0
}
