#!/usr/bin/env bash
#
# ANKH Kernel QEMU Test Runner — test_mode feature
#
# Builds the ANKH kernel with test_mode, boots it in QEMU with serial
# output captured to stdout, and reports pass/fail.
#
# Exit codes:
#   0 — All tests passed
#   1 — One or more tests failed
#   2 — QEMU not found
#   3 — Build failed
#
# Usage:
#   ./test.sh                  # build + test
#   NOBUILD=1 ./test.sh        # skip build
#   TIMEOUT=120 ./test.sh      # override 60s default timeout
#

set -e

SCRIPT_DIR="$(cd "$(dirname "$0")" && pwd)"
PROJECT_ROOT="$SCRIPT_DIR"

CARGO="${CARGO:-cargo}"
QEMU="${QEMU:-qemu-system-x86_64}"
TIMEOUT="${TIMEOUT:-60}"
KERNEL_PATH="${KERNEL_PATH:-$PROJECT_ROOT/target/x86_64-unknown-none/release/ankh}"
NOBUILD="${NOBUILD:-0}"

echo "=========================================="
echo "  ANKH Kernel Test Runner (test_mode)"
echo "=========================================="
echo ""

# ── Step 1: Build kernel ──────────────────────────────────────────────
if [ "$NOBUILD" != "1" ]; then
    echo "[STEP 1/2] Building kernel with test_mode..."
    echo "  $CARGO build --release --features test_mode"
    (cd "$PROJECT_ROOT" && $CARGO build --release --features test_mode)
    BUILD_EXIT=$?
    if [ $BUILD_EXIT -ne 0 ]; then
        echo "[FAIL] Kernel build failed (exit code: $BUILD_EXIT)" >&2
        exit 3
    fi
    echo "[OK] Kernel build succeeded"
    echo ""
else
    echo "[SKIP] Build step skipped (NOBUILD=1)"
fi

# ── Step 2: Check kernel exists ───────────────────────────────────────
if [ ! -f "$KERNEL_PATH" ]; then
    # Try alternative paths
    for alt in \
        "$PROJECT_ROOT/target/x86_64-unknown-none/release/ankh" \
        "$PROJECT_ROOT/target/release/ankh" \
        "$PROJECT_ROOT/ankh.bin"; do
        if [ -f "$alt" ]; then
            KERNEL_PATH="$alt"
            break
        fi
    done
fi
if [ ! -f "$KERNEL_PATH" ]; then
    echo "[FAIL] Kernel not found. Build first or set KERNEL_PATH." >&2
    exit 3
fi
echo "[INFO] Kernel: $KERNEL_PATH"

# ── Step 3: Check QEMU ────────────────────────────────────────────────
if ! command -v "$QEMU" &>/dev/null; then
    echo "[FAIL] QEMU ($QEMU) not found on PATH." >&2
    echo "  Install QEMU or set QEMU env var." >&2
    exit 2
fi
QEMU_PATH="$(command -v "$QEMU")"
echo "[INFO] QEMU: $QEMU_PATH"

# ── Step 4: Run in QEMU and capture serial ────────────────────────────
echo "[STEP 2/2] Launching QEMU..."
echo "  $QEMU_PATH -kernel <kernel> -m 128 -serial stdio -display none -no-reboot -no-shutdown"
echo ""

SERIAL_FILE="$PROJECT_ROOT/test_serial_output.txt"
rm -f "$SERIAL_FILE"

# Run QEMU with serial to file, capture stderr too
# Use a timeout wrapper to kill QEMU after tests complete
"$QEMU_PATH" \
    -kernel "$KERNEL_PATH" \
    -m 128 \
    -serial file:"$SERIAL_FILE" \
    -display none \
    -no-reboot \
    -no-shutdown \
    -d guest_errors \
    -D "$PROJECT_ROOT/test_qemu_log.txt" \
    2>"$PROJECT_ROOT/test_qemu_stderr.txt" &

QEMU_PID=$!

# ── Step 5: Wait for test completion ───────────────────────────────────
echo "  Waiting up to ${TIMEOUT}s for test results..."
START_TIME=$(date +%s)
TEST_COMPLETE=0
SERIAL_CONTENT=""

while [ $TEST_COMPLETE -eq 0 ]; do
    sleep 0.2
    NOW=$(date +%s)
    ELAPSED=$((NOW - START_TIME))

    if [ -f "$SERIAL_FILE" ]; then
        SERIAL_CONTENT=$(cat "$SERIAL_FILE" 2>/dev/null || true)
        if echo "$SERIAL_CONTENT" | grep -q "TEST_RESULT:"; then
            TEST_COMPLETE=1
            echo "  [DETECTED] Test result line found after ${ELAPSED}s"
        fi
    fi

    if [ $ELAPSED -ge $TIMEOUT ]; then
        echo "  [TIMEOUT] No test result after ${TIMEOUT}s" >&2
        break
    fi

    # Check if QEMU exited
    if ! kill -0 "$QEMU_PID" 2>/dev/null; then
        echo "  [INFO] QEMU exited"
        wait "$QEMU_PID" 2>/dev/null || true
        # Read whatever output we have
        if [ -f "$SERIAL_FILE" ]; then
            SERIAL_CONTENT=$(cat "$SERIAL_FILE" 2>/dev/null || true)
        fi
        break
    fi
done

# ── Step 6: Clean up QEMU ─────────────────────────────────────────────
kill "$QEMU_PID" 2>/dev/null || true
wait "$QEMU_PID" 2>/dev/null || true

# ── Step 7: Parse results ─────────────────────────────────────────────
echo ""
echo "=========================================="
echo "  TEST RESULTS"
echo "=========================================="
echo ""

if [ -z "$SERIAL_CONTENT" ]; then
    echo "[FAIL] No serial output captured" >&2
    if [ -f "$SERIAL_FILE" ]; then
        echo "  (Partial output:)"
        tail -10 "$SERIAL_FILE"
    fi
    exit 1
fi

TEST_PASSES=$(echo "$SERIAL_CONTENT" | grep -c "^TEST_PASS:" 2>/dev/null || true)
TEST_FAILS=$(echo "$SERIAL_CONTENT" | grep -c "^TEST_FAIL:" 2>/dev/null || true)
TEST_SKIPS=$(echo "$SERIAL_CONTENT" | grep -c "^TEST_SKIP:" 2>/dev/null || true)
RESULT_LINE=$(echo "$SERIAL_CONTENT" | grep "^TEST_RESULT:" | tail -1)

echo "  Passes:   $TEST_PASSES"
echo "  Failures: $TEST_FAILS"
echo "  Skipped:  $TEST_SKIPS"

if [ -n "$RESULT_LINE" ]; then
    echo ""
    echo "  $RESULT_LINE"
fi

# Show failure details
FAILURE_DETAILS=$(echo "$SERIAL_CONTENT" | grep "^TEST_FAIL:" || true)
if [ -n "$FAILURE_DETAILS" ]; then
    echo ""
    echo "  FAILED TESTS:"
    echo "$FAILURE_DETAILS" | while IFS= read -r line; do
        echo "    $line"
    done
fi

# Show last 30 lines of output
echo ""
echo "--- Full Serial Output (last 30 lines) ---"
echo "$SERIAL_CONTENT" | tail -30
echo "----------------------------------------"

# ── Step 8: Determine exit code ───────────────────────────────────────
if echo "$RESULT_LINE" | grep -q "ALL PASSED"; then
    echo ""
    echo "[PASS] All tests passed!"
    exit 0
elif echo "$RESULT_LINE" | grep -q "SOME FAILED"; then
    echo ""
    echo "[FAIL] Some tests failed!"
    exit 1
elif [ "$TEST_FAILS" -gt 0 ]; then
    echo ""
    echo "[FAIL] $TEST_FAILS test(s) failed (no TEST_RESULT line)"
    exit 1
elif [ "$TEST_PASSES" -gt 0 ]; then
    echo ""
    echo "[PASS] $TEST_PASSES test(s) passed (no TEST_RESULT line)"
    exit 0
else
    echo ""
    echo "[FAIL] No test markers found in serial output" >&2
    exit 1
fi
