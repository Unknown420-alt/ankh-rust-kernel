#!/usr/bin/env python3
"""
QEMU Test Runner for ANKH kernel.

A unified runner for executing QEMU-based test scripts.

Usage:
  python tests/run_test.py <test_script> [options]

Options:
  --kernel PATH    Path to kernel ELF (default: auto-detect)
  --iso PATH       Path to bootable ISO (overrides --kernel)
  --smp N          Number of CPU cores (default: 1)
  --timeout N      Default timeout in seconds (default: 30)
  --mem N          Memory size in MB (default: 128)
  --display MODE   QEMU display mode (gtk, none)
  --list           List available test scripts
  --verbose        Verbose output
  --help           Show this help message

Examples:
  python tests/run_test.py tests/test_boot.py --timeout 60
  python tests/run_test.py tests/test_commands.py --smp 2
  python tests/run_test.py tests/test_syscalls.py --kernel ankh.bin
"""

import sys
import os
import argparse
import importlib.util
import traceback

# Add project root to path
sys.path.insert(0, os.path.dirname(os.path.dirname(os.path.abspath(__file__))))


def list_tests():
    """List available test scripts in the tests/ directory."""
    test_dir = os.path.dirname(os.path.abspath(__file__))
    tests = []
    for f in sorted(os.listdir(test_dir)):
        if f.startswith("test_") and f.endswith(".py") and f != "run_test.py":
            tests.append(f)
    print("Available test scripts:")
    for t in tests:
        desc = ""
        doc = _get_docstring(os.path.join(test_dir, t))
        if doc:
            desc = doc.split("\n")[0].strip()
        print(f"  {t:40s} {desc}")
    return 0


def _get_docstring(path):
    """Extract first line of module docstring."""
    try:
        with open(path) as f:
            content = f.read()
        if content.startswith("\"\"\""):
            end = content.find("\"\"\"", 3)
            return content[3:end]
    except:
        pass
    return ""


def main():
    parser = argparse.ArgumentParser(
        description="QEMU Test Runner for ANKH kernel",
        formatter_class=argparse.RawDescriptionHelpFormatter,
        epilog=__doc__,
    )
    parser.add_argument("test_script", nargs="?", help="Test script to run")
    parser.add_argument("--kernel", help="Path to kernel ELF")
    parser.add_argument("--iso", help="Path to bootable ISO")
    parser.add_argument("--smp", type=int, default=1, help="CPU count")
    parser.add_argument("--timeout", type=int, default=30, help="Default timeout")
    parser.add_argument("--mem", type=int, default=128, help="Memory in MB")
    parser.add_argument("--display", choices=["gtk", "none"], help="Display mode")
    parser.add_argument("--list", action="store_true", help="List available tests")
    parser.add_argument("--verbose", action="store_true", help="Verbose output")
    parser.add_argument("--extra-args", help="Extra QEMU args (comma-separated)")

    args = parser.parse_args()

    if args.list:
        return list_tests()

    if not args.test_script:
        parser.print_help()
        return 1

    # Resolve test script path
    test_path = args.test_script
    if not os.path.isabs(test_path):
        test_path = os.path.join(os.getcwd(), test_path)
    if not os.path.exists(test_path):
        test_path = os.path.join(os.path.dirname(__file__), args.test_script)
    if not os.path.exists(test_path):
        print(f"Error: test script not found: {args.test_script}", file=sys.stderr)
        return 1

    # Set environment variables for the test
    env = os.environ.copy()
    if args.kernel:
        env["ANKH_KERNEL"] = os.path.abspath(args.kernel)
    if args.iso:
        env["ANKH_ISO"] = os.path.abspath(args.iso)
    if args.smp:
        env["ANKH_SMP"] = str(args.smp)
    if args.timeout:
        env["ANKH_TIMEOUT"] = str(args.timeout)
    if args.mem:
        env["ANKH_MEM"] = str(args.mem)
    if args.display:
        env["ANKH_DISPLAY"] = args.display

    if args.verbose:
        print(f"[RUNNER] Executing: {test_path}", file=sys.stderr)
        if args.kernel:
            print(f"[RUNNER] Kernel: {os.path.abspath(args.kernel)}", file=sys.stderr)

    # Execute the test script
    try:
        result = subprocess_run(test_path, env=env)
        return result
    except KeyboardInterrupt:
        print("\nInterrupted.", file=sys.stderr)
        return 1


def subprocess_run(test_path, env):
    """Run test script as a subprocess."""
    import subprocess
    result = subprocess.run(
        [sys.executable, test_path],
        env=env,
        cwd=os.path.dirname(test_path),
    )
    return result.returncode


if __name__ == "__main__":
    sys.exit(main())
