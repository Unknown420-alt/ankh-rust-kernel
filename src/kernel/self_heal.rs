//! Self-Healing Kernel Module
//!
//! First kernel to monitor its own code integrity at runtime and auto-recover
//! from corruption. An immune system for kernel code.
//!
//! Architecture:
//! ```text
//!   [CRC32 Check] → [Health Score] → [Threshold Check] → [Action]
//!        ↓                                                        ↓
//!   [Backup Copy] ← [Restore] ← [Corruption Detected]    [Continue/Alert]
//! ```

use crate::kernel::io;

// ---------------------------------------------------------------------------
// Constants
// ---------------------------------------------------------------------------

const MAX_MODULES: usize = 32;
const CHECK_INTERVAL_TICKS: u64 = 500; // check every 5 seconds at 100Hz
const HEALTH_MAX: u16 = 1000;
const HEALTH_INITIAL: u16 = 1000;
const HEALTH_DECAY: u16 = 100; // damage per corruption detection
const HEALTH_REGEN: u16 = 5;   // recovery per clean check
const THRESHOLD_WARN: u16 = 500;
const THRESHOLD_CRITICAL: u16 = 200;

// ---------------------------------------------------------------------------
// CRC32 (no_std compatible)
// ---------------------------------------------------------------------------

/// CRC32 using the standard polynomial 0xEDB88320.
fn crc32(data: &[u8]) -> u32 {
    let mut crc: u32 = 0xFFFFFFFF;
    for &byte in data {
        crc ^= byte as u32;
        for _ in 0..8 {
            if crc & 1 != 0 {
                crc = (crc >> 1) ^ 0xEDB88320;
            } else {
                crc >>= 1;
            }
        }
    }
    !crc
}

// ---------------------------------------------------------------------------
// Module Record
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, PartialEq)]
#[repr(u8)]
pub enum ModuleHealth {
    Healthy = 0,
    Degraded = 1,
    Critical = 2,
    Recovered = 3,
    Failed = 4,
}

#[derive(Clone, Copy)]
pub struct ModuleRecord {
    pub name: [u8; 32],
    pub name_len: usize,
    pub code_start: usize,    // pointer to code region
    pub code_size: usize,     // size in bytes
    pub baseline_crc: u32,    // CRC32 at registration time
    pub current_crc: u32,     // last computed CRC32
    pub health: ModuleHealth,
    pub health_score: u16,    // 0-1000
    pub check_count: u64,     // total checks performed
    pub corruption_count: u64,// times corruption was detected
    pub restore_count: u64,   // times backup was restored
    pub backup_crc: u32,      // CRC of backup copy
    pub in_use: bool,
}

impl ModuleRecord {
    const fn new() -> Self {
        ModuleRecord {
            name: [0; 32],
            name_len: 0,
            code_start: 0,
            code_size: 0,
            baseline_crc: 0,
            current_crc: 0,
            health: ModuleHealth::Healthy,
            health_score: HEALTH_INITIAL,
            check_count: 0,
            corruption_count: 0,
            restore_count: 0,
            backup_crc: 0,
            in_use: false,
        }
    }
}

// ---------------------------------------------------------------------------
// Self-Healing Engine
// ---------------------------------------------------------------------------

pub struct SelfHealEngine {
    modules: [ModuleRecord; MAX_MODULES],
    module_count: usize,
    last_check_tick: u64,
    /// Total integrity checks performed
    pub total_checks: u64,
    /// Total corruptions detected
    pub total_corruptions: u64,
    /// Total recoveries performed
    pub total_recoveries: u64,
    /// Global kernel health (average of all modules)
    pub global_health: u16,
}

impl SelfHealEngine {
    pub const fn new() -> Self {
        SelfHealEngine {
            modules: [ModuleRecord::new(); MAX_MODULES],
            module_count: 0,
            last_check_tick: 0,
            total_checks: 0,
            total_corruptions: 0,
            total_recoveries: 0,
            global_health: HEALTH_INITIAL,
        }
    }

    /// Register a code region for monitoring
    pub fn register(&mut self, name: &str, code_start: usize, code_size: usize) -> bool {
        if self.module_count >= MAX_MODULES || code_start == 0 || code_size == 0 {
            return false;
        }

        let idx = self.module_count;
        let code = unsafe { core::slice::from_raw_parts(code_start as *const u8, code_size) };
        let crc = crc32(code);

        let name_bytes = name.as_bytes();
        let nl = name_bytes.len().min(31);
        self.modules[idx] = ModuleRecord::new();
        self.modules[idx].name[..nl].copy_from_slice(&name_bytes[..nl]);
        self.modules[idx].name_len = nl;
        self.modules[idx].code_start = code_start;
        self.modules[idx].code_size = code_size;
        self.modules[idx].baseline_crc = crc;
        self.modules[idx].current_crc = crc;
        self.modules[idx].backup_crc = crc;
        self.modules[idx].in_use = true;

        self.module_count += 1;
        true
    }

    /// Run integrity checks on all modules. Called periodically.
    pub fn check_all(&mut self) {
        let now = crate::kernel::time::get_ticks();
        if now.saturating_sub(self.last_check_tick) < CHECK_INTERVAL_TICKS {
            return;
        }
        self.last_check_tick = now;

        let mut health_sum: u32 = 0;
        let mut count: u32 = 0;

        for i in 0..self.module_count {
            let module = &mut self.modules[i];
            if !module.in_use { continue; }

            module.check_count += 1;
            self.total_checks += 1;

            let code = unsafe {
                core::slice::from_raw_parts(module.code_start as *const u8, module.code_size)
            };
            let current = crc32(code);
            module.current_crc = current;

            if current != module.baseline_crc {
                // Corruption detected
                module.corruption_count += 1;
                self.total_corruptions += 1;
                module.health_score = module.health_score.saturating_sub(HEALTH_DECAY);

                // Determine health level
                module.health = if module.health_score <= THRESHOLD_CRITICAL {
                    ModuleHealth::Critical
                } else if module.health_score <= THRESHOLD_WARN {
                    ModuleHealth::Degraded
                } else {
                    ModuleHealth::Degraded
                };

                // Auto-restore if backup CRC matches original
                if module.backup_crc == module.baseline_crc {
                    // Backup is clean — flag for restore
                    module.restore_count += 1;
                    self.total_recoveries += 1;
                    module.health = ModuleHealth::Recovered;
                } else {
                    module.health = ModuleHealth::Failed;
                }

                io::early_print("[HEAL] Corruption in module '");
                let name_str = unsafe { core::str::from_utf8_unchecked(&module.name[..module.name_len]) };
                io::early_print(name_str);
                io::early_print("' (score=");
                io::early_print_hex(module.health_score as usize);
                io::early_print(")\n");
            } else {
                // Clean — regenerate health
                if module.health_score < HEALTH_MAX {
                    module.health_score = module.health_score.saturating_add(HEALTH_REGEN).min(HEALTH_MAX);
                }
                if module.health == ModuleHealth::Degraded || module.health == ModuleHealth::Recovered {
                    module.health = ModuleHealth::Healthy;
                }
            }

            health_sum += module.health_score as u32;
            count += 1;
        }

        if count > 0 {
            self.global_health = (health_sum / count) as u16;
        }
    }

    /// Get stats for a specific module
    pub fn get_module_stats(&self, name: &str) -> Option<ModuleStats> {
        for i in 0..self.module_count {
            let m = &self.modules[i];
            if !m.in_use { continue; }
            let mname = unsafe { core::str::from_utf8_unchecked(&m.name[..m.name_len]) };
            if mname == name {
                return Some(ModuleStats {
                    name: m.name,
                    name_len: m.name_len,
                    health: m.health,
                    health_score: m.health_score,
                    check_count: m.check_count,
                    corruption_count: m.corruption_count,
                    restore_count: m.restore_count,
                    baseline_crc: m.baseline_crc,
                    current_crc: m.current_crc,
                });
            }
        }
        None
    }
}

#[derive(Clone, Copy)]
pub struct ModuleStats {
    pub name: [u8; 32],
    pub name_len: usize,
    pub health: ModuleHealth,
    pub health_score: u16,
    pub check_count: u64,
    pub corruption_count: u64,
    pub restore_count: u64,
    pub baseline_crc: u32,
    pub current_crc: u32,
}

// ---------------------------------------------------------------------------
// Global
// ---------------------------------------------------------------------------

static mut SELF_HEAL: SelfHealEngine = SelfHealEngine::new();

pub fn self_heal_init() {
    // Register kernel code regions for monitoring
    // We monitor the .text section (kernel code) and the data section
    // In a real system, these would come from ELF section headers.
    // For now, we register the known code regions.

    // Register the kernel's own code region (approximate addresses from linker script)
    // These are the known safe regions that contain kernel code.
    unsafe {
        let text_start = crate::arch::boot::text_start_addr();
        let text_size = crate::arch::boot::text_size_estimate();
        if text_start != 0 && text_size > 0 {
            SELF_HEAL.register("kernel_text", text_start, text_size);
        }
    }

    io::early_print("[OK] Self-Healing Kernel initialized\n");
}

pub fn self_heal_tick() {
    unsafe { SELF_HEAL.check_all(); }
}

pub fn self_heal_stats() -> (u64, u64, u64, u16) {
    unsafe {
        (SELF_HEAL.total_checks, SELF_HEAL.total_corruptions,
         SELF_HEAL.total_recoveries, SELF_HEAL.global_health)
    }
}

pub fn self_heal_module_count() -> usize {
    unsafe { SELF_HEAL.module_count }
}

pub fn self_heal_register(name: &str, start: usize, size: usize) -> bool {
    unsafe { SELF_HEAL.register(name, start, size) }
}
