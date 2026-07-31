#!/usr/bin/env python3
"""
Boot test: Verify ANKH kernel boots to shell prompt.

Launches QEMU, waits for the shell prompt "/ $ ",
and verifies the kernel boot messages appear.
"""

import sys
import os
import time

# Add parent dir to path for imports
sys.path.insert(0, os.path.dirname(os.path.dirname(os.path.abspath(__file__))))

from tests.qemu_harness import QemuHarness, TestRunner, find_kernel


def test_boot_to_shell():
    """Verify kernel boots and shows shell prompt."""
    kernel = find_kernel()
    if not kernel:
        print("  SKIP: No kernel found. Build with 'cargo build --release'")
        return True  # soft skip

    qemu = QemuHarness(
        kernel=kernel,
        smp=1,
        timeout=60,
    )
    qemu.start()

    try:
        # Wait for shell prompt
        output = qemu.console_until("$ ", timeout=40)

        # Verify expected boot messages
        checks = [
            "ANKH Kernel v0.1.0",
            "SYSCALL_TEST",
            "$ ",
        ]

        for check in checks:
            if check not in output:
                print(f"  Missing boot message: '{check}'")
                print(f"  Output: {output[:500]}...")
                return False

        print(f"  Boot output OK ({len(output)} chars)")
        print(f"  First line: {output.split(chr(10))[0]}")
        return True

    finally:
        qemu.stop()


def test_prompt_visible():
    """Verify shell prompt appears and is interactive."""
    kernel = find_kernel()
    if not kernel:
        return True

    qemu = QemuHarness(kernel=kernel, smp=1, timeout=60)
    qemu.start()

    try:
        # Wait for first prompt
        qemu.console_until("$ ", timeout=40)
        time.sleep(1)

        # Send empty line - should get another prompt
        qemu.serial_write("")
        time.sleep(1)
        output = qemu.serial_read(timeout=3)

        if "$ " in output:
            return True
        else:
            print(f"  No prompt after empty command")
            print(f"  Output: {output[:300]}")
            return False
    finally:
        qemu.stop()


def test_boot_with_iso():
    """Verify boot from ISO (if available)."""
    # Check if ISO exists
    iso_candidates = [
        "ankh_boot.iso",
        "ankh_final.iso",
        "ankh.iso",
    ]
    iso_path = None
    for c in iso_candidates:
        if os.path.exists(c):
            iso_path = os.path.abspath(c)
            break

    if not iso_path:
        print("  SKIP: No bootable ISO found")
        return True

    qemu = QemuHarness(iso=iso_path, smp=1, timeout=60)
    qemu.start()

    try:
        output = qemu.console_until("$ ", timeout=45)

        if "ANKH" in output and "$ " in output:
            print(f"  ISO boot OK from {iso_path}")
            return True
        else:
            print(f"  ISO boot: prompt not found")
            return False
    finally:
        qemu.stop()


if __name__ == "__main__":
    runner = TestRunner()
    runner.run(test_boot_to_shell, "Boot to shell prompt")
    runner.run(test_prompt_visible, "Shell prompt interactive")
    runner.run(test_boot_with_iso, "Boot from ISO")
    sys.exit(runner.summary())
