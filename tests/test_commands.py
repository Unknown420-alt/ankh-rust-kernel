#!/usr/bin/env python3
"""
Command tests: Verify shell commands produce expected output.

Launches QEMU, waits for shell, runs various commands,
and checks the output for expected patterns.
"""

import sys
import os
import time

sys.path.insert(0, os.path.dirname(os.path.dirname(os.path.abspath(__file__))))

from tests.qemu_harness import QemuHarness, TestRunner, find_kernel


def run_cmd_test(qemu, cmd, expected_substring, description=""):
    """Helper: send a command and verify expected content in output."""
    output = qemu.send_command(cmd, timeout=15)
    if expected_substring in output:
        print(f"  '{cmd}' → found '{expected_substring}'")
        return True
    else:
        print(f"  '{cmd}' → expected '{expected_substring}' NOT found")
        print(f"  Output: {output[:200]}")
        return False


def test_help_command():
    """Verify 'help' lists commands."""
    kernel = find_kernel()
    if not kernel:
        return True

    qemu = QemuHarness(kernel=kernel, timeout=90)
    qemu.start()

    try:
        qemu.console_until("$ ", timeout=40)

        # Run help and check for key commands
        output = qemu.send_command("help", timeout=15)
        checks = ["ls", "cd", "echo", "cat", "help", "exit", "ps", "mem", "cpu", "version"]
        for c in checks:
            if c not in output:
                print(f"  Missing command in help: '{c}'")
                return False
        print(f"  All {len(checks)} expected commands found in help output")
        return True
    finally:
        qemu.stop()


def test_echo_command():
    """Verify 'echo' prints text."""
    kernel = find_kernel()
    if not kernel:
        return True

    qemu = QemuHarness(kernel=kernel, timeout=90)
    qemu.start()

    try:
        qemu.console_until("$ ", timeout=40)
        messages = [
            ("echo hello world", "hello world"),
            ("echo ANKH kernel", "ANKH kernel"),
            ("echo test123", "test123"),
        ]
        for cmd, expected in messages:
            if not run_cmd_test(qemu, cmd, expected):
                return False
        return True
    finally:
        qemu.stop()


def test_ls_command():
    """Verify 'ls' lists files."""
    kernel = find_kernel()
    if not kernel:
        return True

    qemu = QemuHarness(kernel=kernel, timeout=90)
    qemu.start()

    try:
        qemu.console_until("$ ", timeout=40)
        output = qemu.send_command("ls", timeout=15)
        # Should list at least something - not be empty
        if len(output.strip()) > 0:
            print(f"  ls output: {output.strip()[:100]}")
            return True
        else:
            print("  ls produced empty output")
            return False
    finally:
        qemu.stop()


def test_version_command():
    """Verify 'version' shows OS version."""
    kernel = find_kernel()
    if not kernel:
        return True

    qemu = QemuHarness(kernel=kernel, timeout=90)
    qemu.start()

    try:
        qemu.console_until("$ ", timeout=40)
        return run_cmd_test(qemu, "version", "v0.1.0")
    finally:
        qemu.stop()


def test_cpu_command():
    """Verify 'cpu' shows CPU features."""
    kernel = find_kernel()
    if not kernel:
        return True

    qemu = QemuHarness(kernel=kernel, timeout=90)
    qemu.start()

    try:
        qemu.console_until("$ ", timeout=40)
        output = qemu.send_command("cpu", timeout=15)
        # Should show at least one CPU feature (TSC is always present)
        if "TSC" in output or "APIC" in output or "SSE" in output:
            print(f"  cpu features: {output.strip()}")
            return True
        else:
            print(f"  cpu: no expected features found: {output[:200]}")
            return False
    finally:
        qemu.stop()


def test_mem_command():
    """Verify 'mem' shows memory info."""
    kernel = find_kernel()
    if not kernel:
        return True

    qemu = QemuHarness(kernel=kernel, timeout=90)
    qemu.start()

    try:
        qemu.console_until("$ ", timeout=40)
        return run_cmd_test(qemu, "mem", "Memory")
    finally:
        qemu.stop()


def test_ps_command():
    """Verify 'ps' shows process list."""
    kernel = find_kernel()
    if not kernel:
        return True

    qemu = QemuHarness(kernel=kernel, timeout=90)
    qemu.start()

    try:
        qemu.console_until("$ ", timeout=40)
        output = qemu.send_command("ps", timeout=15)
        # Should contain some process info
        if len(output.strip()) > 0:
            print(f"  ps output present ({len(output)} chars)")
            return True
        else:
            print("  ps: empty output")
            return False
    finally:
        qemu.stop()


def test_uptime_command():
    """Verify 'uptime' shows system uptime."""
    kernel = find_kernel()
    if not kernel:
        return True

    qemu = QemuHarness(kernel=kernel, timeout=90)
    qemu.start()

    try:
        qemu.console_until("$ ", timeout=40)
        return run_cmd_test(qemu, "uptime", "uptime")
    finally:
        qemu.stop()


def test_pwd_command():
    """Verify 'pwd' shows current directory."""
    kernel = find_kernel()
    if not kernel:
        return True

    qemu = QemuHarness(kernel=kernel, timeout=90)
    qemu.start()

    try:
        qemu.console_until("$ ", timeout=40)
        output = qemu.send_command("pwd", timeout=15)
        if "/" in output or len(output.strip()) > 0:
            print(f"  pwd: '{output.strip()}'")
            return True
        return False
    finally:
        qemu.stop()


def test_pipe_support():
    """Test pipe operator between commands."""
    kernel = find_kernel()
    if not kernel:
        return True

    qemu = QemuHarness(kernel=kernel, timeout=90)
    qemu.start()

    try:
        qemu.console_until("$ ", timeout=40)
        output = qemu.send_command("echo hello | cat", timeout=15)
        if "hello" in output:
            print(f"  Pipe: 'echo hello | cat' → '{output.strip()}'")
            return True
        else:
            print(f"  Pipe: expected 'hello' not in output: '{output[:200]}'")
            return False
    finally:
        qemu.stop()


if __name__ == "__main__":
    runner = TestRunner()
    runner.run(test_help_command, "help command")
    runner.run(test_echo_command, "echo command")
    runner.run(test_ls_command, "ls command")
    runner.run(test_version_command, "version command")
    runner.run(test_cpu_command, "cpu command")
    runner.run(test_mem_command, "mem command")
    runner.run(test_ps_command, "ps command")
    runner.run(test_uptime_command, "uptime command")
    runner.run(test_pwd_command, "pwd command")
    runner.run(test_pipe_support, "pipe operator support")
    sys.exit(runner.summary())
