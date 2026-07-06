#!/usr/bin/env bash
# fix_and_build.sh — Diagnose, fix, build, and verify the ANKH kernel.
# Idempotent: safe to run multiple times.
set -euo pipefail

RED='\033[0;31m'; GREEN='\033[0;32m'; NC='\033[0m'
pass() { echo -e "${GREEN}PASS${NC}: $1"; }
fail() { echo -e "${RED}FAIL${NC}: $1"; ERRORS=$((ERRORS+1)); }

KERNEL="target/x86_64-ankh/release/ankh.elf"
ERRORS=0

echo "══ ANKH Kernel Build Diagnostics ══"

# 1. Check boot32.S header constants
grep -q "0x1BADB002" boot32.S && pass "multiboot1 magic in boot32.S" || fail "magic missing"
grep -q "0x100.*eax" boot32.S && pass "EFER.LME uses 0x100" || fail "EFER bit wrong (need 0x100)"

# 2. Check linker script
grep -q ".multiboot" ankh.ld && pass ".multiboot in linker script" || fail "no .multiboot in ankh.ld"

# 3. Build
make kernel 2>&1 || fail "build failed"

# 4. Verify
[ -f "$KERNEL" ] || { fail "kernel not found"; exit 1; }

python3 scripts/check_multiboot.py "$KERNEL" 2>&1 || fail "multiboot header invalid"

readelf -S "$KERNEL" | grep -m1 ".multiboot" | grep -q "\[ 1\]" && \
    pass ".multiboot is first section" || fail ".multiboot not first"

# 5. Check EFER in boot32.o
OUT="target/x86_64-ankh/release"
if [ -f "$OUT/boot32.o" ]; then
    objdump -d "$OUT/boot32.o" | grep -q "0x100.*eax" && \
        pass "boot32.o has orl \$0x100" || fail "boot32.o EFER wrong"
fi

echo "══ Result: $ERRORS failure(s) ══"
exit $ERRORS
