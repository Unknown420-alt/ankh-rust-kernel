# ANKH Kernel Makefile
#
# Two-stage link: 32-bit boot stub + 64-bit Rust kernel → ELF64 binary.
# We use ld.lld (not i686-elf-ld) because the Rust kernel is x86_64.
# A 32-bit linker rejects 64-bit relocations. ld.lld handles both.

LD          ?= ld.lld
GCC         ?= gcc
PYTHON      ?= python3
QEMU        ?= qemu-system-x86_64

CARGO_FLAGS  = --release --target x86_64-ankh
OUT          = target/x86_64-ankh/release
KERNEL_ELF   = $(OUT)/ankh.elf
BOOT32_OBJ   = $(OUT)/boot32.o
RUST_LIB     = $(OUT)/libankh.a

.PHONY: all kernel verify grub iso qemu ci clean

all: kernel verify

# ── Stage 1: 32-bit boot stub ──────────────────────────────────────
$(BOOT32_OBJ): boot32.S
	@mkdir -p $(OUT)
	$(GCC) -m32 -ffreestanding -nostdlib -c -o $@ $<

# ── Stage 2: Rust kernel → static library ──────────────────────────
$(RUST_LIB):
	cargo rustc --lib $(CARGO_FLAGS) -- --crate-type=staticlib

# ── Stage 3: Link ──────────────────────────────────────────────────
$(KERNEL_ELF): $(BOOT32_OBJ) $(RUST_LIB)
	$(LD) -m elf_x86_64 \
		-z max-page-size=0x1000 \
		--build-id=none \
		-T ankh.ld \
		-o $@ \
		$(BOOT32_OBJ) \
		$(RUST_LIB)

kernel: $(KERNEL_ELF)

# ── Verify ─────────────────────────────────────────────────────────
verify: $(KERNEL_ELF)
	$(PYTHON) scripts/check_multiboot.py $(KERNEL_ELF)
	@readelf -h $(KERNEL_ELF) | grep -q "Class.*ELF64" || \
		(echo "FAIL: not ELF64"; exit 1)
	@readelf -S $(KERNEL_ELF) | grep -m1 ".multiboot" | grep -q "\[ 1\]" || \
		(echo "FAIL: .multiboot not first section"; exit 1)
	@echo "All checks passed"

# ── QEMU ───────────────────────────────────────────────────────────
qemu: kernel
	$(QEMU) -kernel $(KERNEL_ELF) -m 128M -nographic -serial stdio

# ── GRUB ISO ───────────────────────────────────────────────────────
iso: kernel
	@mkdir -p isodir/boot/grub
	cp $(KERNEL_ELF) isodir/boot/ankh.elf
	cp grub.cfg isodir/boot/grub/grub.cfg
	grub-mkrescue -o ankh.iso isodir 2>&1

# ── CI gate ────────────────────────────────────────────────────────
ci: kernel verify
	@echo "CI PASS"

# ── Clean ──────────────────────────────────────────────────────────
clean:
	cargo clean
	rm -f $(BOOT32_OBJ) $(KERNEL_ELF) ankh.iso
	rm -rf isodir
