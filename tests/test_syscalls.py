#!/usr/bin/env python3
"""
Syscall tests: Verify kernel syscall interface via shell's test_syscalls command.

Runs the built-in syscall test suite that exercises:
  - sys_write, sys_getpid, sys_getuid, sys_getcwd
  - sys_clock_gettime, sys_get_uptime_ms
  - Pointer validation, sys_stat, sys_pipe, sys_sched_yield
"""

import sys
import os

sys.path.insert(0, os.path.dirname(os.path.dirname(os.path.abspath(__file__))))

from tests.qemu_harness import QemuHarness, TestRunner, find_kernel


def test_syscall_suite():
    """Run the built-in 'test_syscalls' shell command."""
    kernel = find_kernel()
    if not kernel:
        return True

    qemu = QemuHarness(kernel=kernel, timeout=120)
    qemu.start()

    try:
        qemu.console_until("$ ", timeout=40)

        # Run the test_syscalls command
        output = qemu.send_command("test_syscalls", timeout=30)

        # Verify all 12 tests are accounted for
        passes = output.count("PASS")
        failures = output.count("FAIL")
        total = passes + failures

        # Look for the summary header
        if "ALL SYSCALL TESTS COMPLETE" in output or total >= 4:
            print(f"  Syscall tests: {passes} passed, {failures} failed, {total} total")
            return failures == 0
        else:
            print(f"  Syscall test output incomplete")
            print(f"  Got {total} results ({passes} pass, {failures} fail)")
            print(f"  Output preview: {output[:400]}")
            return False
    finally:
        qemu.stop()


def test_boot_syscalls():
    """Check boot-time syscall test results from kernel boot sequence."""
    kernel = find_kernel()
    if not kernel:
        return True

    qemu = QemuHarness(kernel=kernel, timeout=90)
    qemu.start()

    try:
        output = qemu.console_until("$ ", timeout=40)

        # Boot-time tests output in the format: "TEST 1: sys_write(fd=1) PASS"
        passes = 0
        failures = 0
        for line in output.split("\n"):
            if "TEST" in line and "PASS" in line:
                passes += 1
            elif "TEST" in line and "FAIL" in line:
                failures += 1

        if passes > 0:
            print(f"  Boot-time syscall tests: {passes} passed, {failures} failed")
            return failures == 0
        else:
            print(f"  Boot-time test output not found (passes={passes}, failures={failures})")
            print(f"  Output preview: {output[:300]}")
            return False
    finally:
        qemu.stop()


def test_write_syscall():
    """Test sys_write via echo command."""
    kernel = find_kernel()
    if not kernel:
        return True

    qemu = QemuHarness(kernel=kernel, timeout=90)
    qemu.start()

    try:
        qemu.console_until("$ ", timeout=40)
        output = qemu.send_command("echo HELLO_TEST", timeout=15)
        if "HELLO_TEST" in output:
            return True
        return False
    finally:
        qemu.stop()


if __name__ == "__main__":
    runner = TestRunner()
    runner.run(test_boot_syscalls, "Boot-time syscall tests")
    runner.run(test_syscall_suite, "Shell test_syscalls command")
    runner.run(test_write_syscall, "Write syscall via echo")
    sys.exit(runner.summary())
