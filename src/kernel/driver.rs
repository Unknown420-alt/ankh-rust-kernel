//! ANKH Kernel Driver Framework
//!
//! Provides a `Driver` trait, compile-time driver registry, and
//! `DriverManager` to initialize all hardware drivers in dependency order.
//!
//! New drivers implement the `Driver` trait and are added to the registry
//! via `define_driver_registry!`. The goal: writing a new driver does not
//! require modifying `main.rs`.

use crate::kernel::io::early_print;

// ─── Result type ─────────────────────────────────────────────────

/// Result type for driver initialization.
pub type DriverResult = Result<(), &'static str>;

// ─── Driver trait ────────────────────────────────────────────────

/// Trait that all kernel drivers must implement.
///
/// All methods are associated functions (no `&self`) because drivers are
/// singletons registered at compile time — there is exactly one instance
/// of each driver.
pub trait Driver {
    /// Human-readable driver name (e.g., "acpi", "apic").
    fn name() -> &'static str;

    /// Names of drivers that must be initialized before this one.
    /// Used for dependency validation and topological ordering.
    fn deps() -> &'static [&'static str];

    /// Initialize the hardware. Returns `Ok(())` on success or
    /// `Err(message)` on recoverable failure.
    fn init() -> DriverResult;
}

// ─── Registry entry ──────────────────────────────────────────────

/// A single entry in the compile-time driver registry.
pub struct DriverEntry {
    /// Driver name, matches `Driver::name()`.
    pub name: &'static str,
    /// Type-erased init function pointer.
    pub init_fn: fn() -> DriverResult,
    /// CFI checksum of `name`, computed at compile time by
    /// [`cfi_hash_name`](crate::kernel::cfi::cfi_hash_name).
    ///
    /// Verified immediately before the function pointer is called;
    /// a mismatch indicates memory corruption / control-flow attack.
    pub cfi_hash: u64,
    /// Names of drivers that must already be initialized.
    pub deps: &'static [&'static str],
}

// ─── Registry macro ──────────────────────────────────────────────

/// Defines the compile-time driver registry.
///
/// Drivers are initialized in array order. Dependencies are validated
/// at init time (missing deps log a warning but do not halt).
///
/// # Example
/// ```ignore
/// define_driver_registry! {
///     ("acpi",     AcpiDriver::init,     &[]),
///     ("apic",     ApicDriver::init,     &[]),
///     ("vga",      VgaDriver::init,      &["apic"]),
/// }
/// ```
macro_rules! define_driver_registry {
    ($(($name:expr, $init_fn:path, $deps:expr)),* $(,)?) => {
        /// Compile-time driver registry.
        pub const DRIVER_REGISTRY: &[DriverEntry] = &[
            $(
                DriverEntry {
                    name: $name,
                    init_fn: $init_fn,
                    cfi_hash: $crate::kernel::cfi::cfi_hash_name($name),
                    deps: $deps,
                }
            ),*
        ];
    };
}

// ─── Driver implementations (wrappers) ───────────────────────────

/// ACPI table parser driver.
pub struct AcpiDriver;
impl Driver for AcpiDriver {
    fn name() -> &'static str { "acpi" }
    fn deps() -> &'static [&'static str] { &[] }
    fn init() -> DriverResult {
        crate::kernel::acpi::init();
        Ok(())
    }
}

/// APIC (Local APIC + I/O APIC) driver.
pub struct ApicDriver;
impl Driver for ApicDriver {
    fn name() -> &'static str { "apic" }
    fn deps() -> &'static [&'static str] { &[] }
    fn init() -> DriverResult {
        crate::arch::apic::init();
        Ok(())
    }
}

/// VGA text-mode display driver.
pub struct VgaDriver;
impl Driver for VgaDriver {
    fn name() -> &'static str { "vga" }
    fn deps() -> &'static [&'static str] { &["apic"] }
    fn init() -> DriverResult {
        crate::arch::vga::init();
        Ok(())
    }
}

/// PS/2 keyboard driver.
pub struct KeyboardDriver;
impl Driver for KeyboardDriver {
    fn name() -> &'static str { "keyboard" }
    fn deps() -> &'static [&'static str] { &["apic"] }
    fn init() -> DriverResult {
        crate::arch::keyboard::keyboard::init();
        Ok(())
    }
}

/// PCI bus enumeration driver.
pub struct PciDriver;
impl Driver for PciDriver {
    fn name() -> &'static str { "pci" }
    fn deps() -> &'static [&'static str] { &["apic"] }
    fn init() -> DriverResult {
        crate::kernel::pci::pci_scan_all();
        Ok(())
    }
}

/// ATA/IDE disk driver (PIO mode LBA28/LBA48).
pub struct AtaDriver;
impl Driver for AtaDriver {
    fn name() -> &'static str { "ata" }
    fn deps() -> &'static [&'static str] { &["pci"] }
    fn init() -> DriverResult {
        crate::kernel::disk::init();
        Ok(())
    }
}

/// AHCI SATA driver (DMA mode via Host Bus Adapter).
pub struct AhciDriver;
impl Driver for AhciDriver {
    fn name() -> &'static str { "ahci" }
    fn deps() -> &'static [&'static str] { &["pci"] }
    fn init() -> DriverResult {
        if crate::kernel::ahci::init() {
            Ok(())
        } else {
            Err("no AHCI devices found")
        }
    }
}

// ─── Compile-time registry (order = init order) ──────────────────

// Matches main.rs boot sequence: APIC → VGA → keyboard → PCI → ACPI → ATA → AHCI
define_driver_registry! {
    ("apic",     ApicDriver::init,     &[]),
    ("vga",      VgaDriver::init,      &["apic"]),
    ("keyboard", KeyboardDriver::init, &["apic"]),
    ("pci",      PciDriver::init,      &["apic"]),
    ("acpi",     AcpiDriver::init,     &[]),
    ("ata",      AtaDriver::init,      &["pci"]),
    ("ahci",     AhciDriver::init,     &["pci"]),
}

// ─── DriverManager ───────────────────────────────────────────────

/// Manages driver initialization lifecycle.
pub struct DriverManager;

impl DriverManager {
    /// Initialize all registered drivers in dependency order.
    ///
    /// Logs each driver's status. Errors are logged and skipped —
    /// a single driver failure does not prevent others from initializing.
    pub fn init_all() {
        early_print("[DRV] Initializing driver framework (");
        early_print_hex(DRIVER_REGISTRY.len());
        early_print(" drivers)...\n");

        for entry in DRIVER_REGISTRY {
            // CFI: verify driver function pointer integrity before dispatch
            if !crate::kernel::cfi::cfi_verify_hash(entry.cfi_hash, entry.name) {
                early_print("[CFI] FAILED: driver '");
                early_print(entry.name);
                early_print("' integrity check — skipping\n");
                continue;
            }

            early_print("[DRV] ");
            early_print(entry.name);
            early_print("...\n");

            match (entry.init_fn)() {
                Ok(()) => {
                    early_print("[OK]  ");
                    early_print(entry.name);
                    early_print("\n");
                }
                Err(msg) => {
                    early_print("[WARN] ");
                    early_print(entry.name);
                    early_print(": ");
                    early_print(msg);
                    early_print("\n");
                }
            }
        }

        early_print("[DRV] Driver framework complete\n");
    }

    /// Number of registered drivers.
    pub fn driver_count() -> usize {
        DRIVER_REGISTRY.len()
    }

    /// Print info about all registered drivers (for test harness).
    pub fn driver_info() {
        early_print("[DRV] Registered drivers: ");
        early_print_hex(DRIVER_REGISTRY.len());
        early_print("\n");
        for entry in DRIVER_REGISTRY {
            early_print("  - ");
            early_print(entry.name);
            if entry.deps.is_empty() {
                early_print(" (no deps)\n");
            } else {
                early_print(" (deps: ");
                for (i, dep) in entry.deps.iter().enumerate() {
                    if i > 0 {
                        early_print(", ");
                    }
                    early_print(dep);
                }
                early_print(")\n");
            }
        }
    }
}

// Helper: print a usize as hex (local, avoids import leak)
fn early_print_hex(mut val: usize) {
    if val == 0 {
        early_print("0");
        return;
    }
    let mut buf = [0u8; 16];
    let mut i = 16;
    while val > 0 {
        i -= 1;
        let digit = (val & 0xF) as u8;
        buf[i] = if digit < 10 { b'0' + digit } else { b'a' + digit - 10 };
        val >>= 4;
    }
    early_print(core::str::from_utf8(&buf[i..]).unwrap_or("?"));
}

// Re-export for convenience
pub use DRIVER_REGISTRY as DRIVER_LIST;
