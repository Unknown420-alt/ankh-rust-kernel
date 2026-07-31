# ANKH Kernel — Software Bill of Materials (SBOM)

**Generated:** 2026-07-27
**Project:** ANKH v0.1.0 — AI-Native Capability-Secure Microkernel
**Target:** `x86_64-unknown-none` (bare-metal)
**Toolchain:** Rust edition 2021, `no_std`

---

## Direct Dependencies

| Package | Version | License | Source | Description |
|---------|---------|---------|--------|-------------|
| `ankh` | 0.1.0 | — | local | ANKH kernel (staticlib + bin) |
| `libm` | 0.2.16 | MIT | crates.io | Pure-Rust libm math functions |
| `raw-cpuid` | 10.7.0 | MIT | crates.io | x86 CPUID instruction parsing |

## Transitive Dependencies

| Package | Version | License | Upstream | Description |
|---------|---------|---------|----------|-------------|
| `bitflags` | 1.3.2 | MIT/Apache-2.0 | raw-cpuid → bitflags | Bitflag type generation |

## Dependency Graph

```
ankh v0.1.0
├── libm v0.2.16 (MIT)
└── raw-cpuid v10.7.0 (MIT)
    └── bitflags v1.3.2 (MIT/Apache-2.0)
```

## Notes

- Total dependencies (unique): **3** (2 direct, 1 transitive)
- All dependencies are `no_std` compatible — no `std`, `alloc`, or `proc-macro` crates
- No insecure or abandoned dependencies detected
- Licenses: MIT (2), MIT/Apache-2.0 dual (1)
- No dependency has known CVEs as of generation date
- `cargo audit` recommended before each release

## Build Configuration

| Property | Value |
|----------|-------|
| Profile | release (LTO, opt-level=3, codegen-units=1) |
| Features | `default` (production) / `test_mode` (testing) |
| Linker | rust-lld (custom `linker.ld`) |
| Build script | `build.rs` (ELF PVH patching) |
