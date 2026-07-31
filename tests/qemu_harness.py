"""
QEMU Test Harness for ANKH Kernel.

Cross-platform (Windows/Linux) harness that:
  1. Builds the kernel (cargo build --release)
  2. Creates a bootable image
  3. Launches QEMU with serial console
  4. Waits for boot messages and shell prompt
  5. Sends shell commands and checks output
  6. Logs all output to tests/logs/ for debugging
  7. Returns exit code 0 for pass, non-zero for fail

Usage:
    from qemu_harness import QemuHarness

    qemu = QemuHarness(kernel="../ankh.bin", smp=2, timeout=60)
    qemu.start()
    output = qemu.console_until("$ ", timeout=30)
    result = qemu.send_command("help")
    qemu.stop()

CLI usage:
    python tests/qemu_harness.py [--qemu-path PATH] [--timeout N] [--build]
"""

import os
import sys
import time
import json
import socket
import subprocess
import threading
import re
import platform
import argparse
import shutil
from datetime import datetime
from pathlib import Path


# ── Config ──────────────────────────────────────────────────────────────

DEFAULT_CONFIG = {
    "boot_expected_strings": [
        "ANKH Kernel v0.1.0",
        "[BOOT]",
        "[KERNEL]",
        "[TIME]",
        "[OK] Running!",
        "$ "
    ],
    "shell_prompt": "$ ",
    "boot_timeout": 45,
    "command_timeout": 15,
    "default_timeout": 30,
    "qemu_memory_mb": 128,
    "qemu_smp": 1,
    "test_cmds": {
        "help": ["help", "ls", "cd", "echo", "exit", "ps", "mem", "cpu", "version"],
        "cpu": ["TSC", "APIC", "SSE"],
        "mem": ["Memory"],
        "version": ["v0.1.0"],
        "uptime": ["uptime"],
        "pwd": ["/"]
    }
}


def load_config(config_path=None):
    """Load test configuration from JSON file, merging with defaults."""
    config = dict(DEFAULT_CONFIG)
    if config_path and os.path.exists(config_path):
        with open(config_path, "r") as f:
            user_config = json.load(f)
        # Deep merge
        for k, v in user_config.items():
            if isinstance(v, dict) and k in config and isinstance(config[k], dict):
                # Both are dicts - merge them
                merged = dict(config[k])
                merged.update(v)
                config[k] = merged
            else:
                config[k] = v
    return config


# ── Path resolution ─────────────────────────────────────────────────────

PROJECT_ROOT = os.path.abspath(os.path.join(os.path.dirname(__file__), ".."))
LOG_DIR = os.path.join(os.path.dirname(__file__), "logs")


def ensure_log_dir():
    """Create tests/logs/ directory if it doesn't exist."""
    os.makedirs(LOG_DIR, exist_ok=True)


def log_path(name):
    """Return a unique log file path in tests/logs/."""
    ensure_log_dir()
    timestamp = datetime.now().strftime("%Y%m%d_%H%M%S")
    safe_name = re.sub(r'[^a-zA-Z0-9_-]', '_', name)
    return os.path.join(LOG_DIR, f"{timestamp}_{safe_name}.log")


def find_qemu(qemu_path=None):
    """Locate QEMU system emulator binary.

    Args:
        qemu_path: Explicit path to QEMU binary. If None, auto-detect.

    Returns:
        Absolute path to QEMU binary, or None if not found.
    """
    if qemu_path:
        if os.path.exists(qemu_path):
            return os.path.abspath(qemu_path)
        # Maybe it's just the executable name on PATH
        which = shutil.which(qemu_path)
        if which:
            return which
        return None

    if platform.system() == "Windows":
        candidates = [
            os.path.join(os.environ.get("ProgramFiles", "C:\\Program Files"), "QEMU", "qemu-system-x86_64.exe"),
            os.path.join(os.environ.get("ProgramFiles(x86)", "C:\\Program Files (x86)"), "QEMU", "qemu-system-x86_64.exe"),
            r"C:\Program Files\QEMU\qemu-system-x86_64.exe",
            r"C:\Tools\QEMU\qemu-system-x86_64.exe",
        ]
        for c in candidates:
            if os.path.exists(c):
                return c
        # Check PATH
        for p in os.environ.get("PATH", "").split(";"):
            q = os.path.join(p, "qemu-system-x86_64.exe")
            if os.path.exists(q):
                return q
    else:
        # Linux / macOS
        candidates = [
            "qemu-system-x86_64",
            "/usr/bin/qemu-system-x86_64",
            "/usr/local/bin/qemu-system-x86_64",
        ]
        for c in candidates:
            which = shutil.which(c)
            if which:
                return which
    return None


def check_qemu_installed(qemu_path=None):
    """Check QEMU is installed. Print helpful error and return False if not."""
    qemu = find_qemu(qemu_path)
    if qemu is None:
        print("=" * 60, file=sys.stderr)
        print("  ERROR: QEMU not found!", file=sys.stderr)
        print("=" * 60, file=sys.stderr)
        print(file=sys.stderr)
        print("  The ANKH kernel test harness requires QEMU.", file=sys.stderr)
        print(file=sys.stderr)
        print("  Installation:", file=sys.stderr)
        print("    Windows: https://www.qemu.org/download/#windows", file=sys.stderr)
        print("    Linux:   apt-get install qemu-system-x86_64", file=sys.stderr)
        print("    macOS:   brew install qemu", file=sys.stderr)
        print(file=sys.stderr)
        print("  Or specify a custom path with --qemu-path:", file=sys.stderr)
        print("    python tests/qemu_harness.py --qemu-path /opt/qemu/bin/qemu-system-x86_64", file=sys.stderr)
        print(file=sys.stderr)
        return False, None
    return True, qemu


def find_kernel(default_path=None):
    """Find the compiled kernel ELF."""
    candidates = [
        default_path,
        os.path.join(PROJECT_ROOT, "target", "x86_64-unknown-none", "release", "ankh"),
        os.path.join(PROJECT_ROOT, "target", "x86_64-unknown-none", "release", "ankh.exe"),
        os.path.join("target", "x86_64-unknown-none", "release", "ankh"),
    ]
    for c in candidates:
        if c and os.path.exists(c):
            return os.path.abspath(c)
    return None


def find_iso(default_path=None):
    """Find a bootable ISO."""
    candidates = [
        default_path,
        os.path.join(PROJECT_ROOT, "ankh.iso"),
        os.path.join(PROJECT_ROOT, "ankh_boot.iso"),
        os.path.join(PROJECT_ROOT, "ankh_final.iso"),
        "ankh.iso",
        "ankh_boot.iso",
    ]
    for c in candidates:
        if c and os.path.exists(c):
            return os.path.abspath(c)
    return None


def build_kernel(project_root=None):
    """Build the ANKH kernel with cargo build --release.

    Args:
        project_root: Path to project root. Defaults to auto-detected.

    Returns:
        True if build succeeded, False otherwise.
    """
    root = project_root or PROJECT_ROOT
    print(f"[BUILD] Building ANKH kernel in {root}...", file=sys.stderr)
    try:
        result = subprocess.run(
            ["cargo", "build", "--release"],
            cwd=root,
            capture_output=True,
            text=True,
            timeout=120,
        )
        if result.returncode == 0:
            print("[BUILD] Kernel build succeeded", file=sys.stderr)
            return True
        else:
            print(f"[BUILD] Kernel build FAILED (exit code {result.returncode})", file=sys.stderr)
            print(f"[BUILD] stderr:\n{result.stderr[:2000]}", file=sys.stderr)
            return False
    except subprocess.TimeoutExpired:
        print("[BUILD] Kernel build timed out (120s)", file=sys.stderr)
        return False
    except FileNotFoundError:
        print("[BUILD] 'cargo' not found. Is Rust installed?", file=sys.stderr)
        return False


def create_bootable_image(project_root=None):
    """Create a bootable image for QEMU.

    Uses the ELF kernel directly with -kernel for PVH boot.
    Also attempts to create an ISO if mkisofs/genisoimage is available.

    Args:
        project_root: Path to project root.

    Returns:
        Tuple of (kernel_path, iso_path) - either may be None.
    """
    root = project_root or PROJECT_ROOT
    kernel = find_kernel(os.path.join(root, "target", "x86_64-unknown-none", "release", "ankh"))

    if not kernel:
        # Try with .exe extension on Windows
        kernel = find_kernel(os.path.join(root, "target", "x86_64-unknown-none", "release", "ankh.exe"))

    if not kernel:
        print("[IMAGE] No kernel ELF found after build", file=sys.stderr)
        return None, None

    print(f"[IMAGE] Kernel ELF: {kernel}", file=sys.stderr)

    # Try to create an ISO using genisoimage/mkisofs if available
    iso_path = None
    for tool in ["genisoimage", "mkisofs"]:
        which = shutil.which(tool)
        if which:
            iso_path = os.path.join(root, "ankh_test.iso")
            iso_root = os.path.join(root, "iso_root")
            os.makedirs(iso_root, exist_ok=True)
            # Copy kernel to iso_root
            shutil.copy2(kernel, os.path.join(iso_root, "ankh.elf"))
            try:
                subprocess.run(
                    [which, "-o", iso_path, iso_root],
                    cwd=root,
                    capture_output=True,
                    timeout=30,
                )
                if os.path.exists(iso_path):
                    print(f"[IMAGE] Bootable ISO created: {iso_path}", file=sys.stderr)
                    break
            except (subprocess.TimeoutExpired, OSError):
                pass

    return kernel, iso_path


# ── QEMU Harness ────────────────────────────────────────────────────────

class QemuHarness:
    """
    QEMU-based test harness for ANKH kernel.

    Launches QEMU with the kernel and provides serial console interaction.

    Args:
        kernel: Path to kernel ELF (for -kernel boot). If None, tries to find one.
        iso: Path to ISO (for -cdrom boot). Takes precedence over kernel if set.
        smp: Number of CPU cores.
        timeout: Default timeout in seconds for operations.
        mem: Memory size in MB.
        serial_port: TCP port for serial connection (0 = auto-select).
        display: QEMU display mode (None = no display, "gtk" = graphical).
        extra_args: Additional QEMU command-line arguments.
        qemu_path: Explicit path to QEMU binary.
        log_file: Path to log file. If None, auto-generate.
    """

    def __init__(self, kernel=None, iso=None, smp=1, timeout=30, mem=128,
                 serial_port=0, display=None, extra_args=None,
                 qemu_path=None, log_file=None):
        # Check QEMU first
        qemu_ok, self.qemu_bin = check_qemu_installed(qemu_path)
        if not qemu_ok:
            raise RuntimeError("QEMU not found. Install QEMU or use --qemu-path.")

        self.kernel = find_kernel(kernel) if not iso else None
        self.iso = find_iso(iso) if iso else None

        if not self.kernel and not self.iso:
            self.kernel = find_kernel()
        if not self.kernel and not self.iso:
            raise RuntimeError(
                "No kernel found. Build first with:\n"
                "  cargo build --release"
            )

        self.smp = smp
        self.timeout = timeout
        self.mem = mem
        self.display = display
        self.extra_args = extra_args or []

        # Set up logging
        self.log_file = log_file or log_path("qemu_harness")
        ensure_log_dir()

        # Find a free TCP port for serial
        if serial_port == 0:
            with socket.socket(socket.AF_INET, socket.SOCK_STREAM) as s:
                s.bind(("127.0.0.1", 0))
                self.serial_port = s.getsockname()[1]
        else:
            self.serial_port = serial_port

        self.process = None
        self.sock = None
        self.read_buffer = b""
        self._lock = threading.Lock()
        self._stop_event = threading.Event()
        self._reader_thread = None

    def start(self):
        """Launch QEMU and connect to serial console."""
        cmd = [
            self.qemu_bin,
            "-m", str(self.mem),
            "-smp", str(self.smp),
            "-serial", f"tcp:127.0.0.1:{self.serial_port},server,nowait",
            "-no-reboot",
            "-no-shutdown",
            "-display", self.display or "none",
            "-monitor", "none",
        ]

        if self.iso:
            cmd += ["-cdrom", self.iso]
        elif self.kernel:
            cmd += ["-kernel", self.kernel]

        if self.extra_args:
            cmd += self.extra_args

        # Add VirtIO NIC for network tests
        cmd += [
            "-netdev", "user,id=net0,hostfwd=tcp::7000-:7",
            "-device", "virtio-net-pci,netdev=net0,disable-legacy=off,disable-modern=on",
        ]

        cmd_str = " ".join(cmd)
        print(f"[QEMU] Launching: {cmd_str}", file=sys.stderr)
        self._log(f"[QEMU] Command: {cmd_str}\n")

        self.process = subprocess.Popen(
            cmd,
            stdout=subprocess.DEVNULL,
            stderr=subprocess.DEVNULL,
        )

        # Wait for QEMU to start and listen on serial port
        self.sock = self._connect_serial(timeout=15)
        if self.sock is None:
            self.stop()
            raise RuntimeError("Failed to connect to QEMU serial console")

        # Start background reader thread
        self._reader_thread = threading.Thread(target=self._reader_loop, daemon=True)
        self._reader_thread.start()

        return self

    def _connect_serial(self, timeout=15):
        """Connect to QEMU serial TCP port."""
        deadline = time.time() + timeout
        while time.time() < deadline:
            try:
                s = socket.socket(socket.AF_INET, socket.SOCK_STREAM)
                s.settimeout(1)
                s.connect(("127.0.0.1", self.serial_port))
                s.settimeout(None)
                return s
            except (ConnectionRefusedError, OSError):
                time.sleep(0.25)
            finally:
                try:
                    s.close()
                except Exception:
                    pass
        return None

    def _reader_loop(self):
        """Background thread: continuously read serial data into buffer."""
        while not self._stop_event.is_set():
            if self.sock is None:
                break
            try:
                data = self.sock.recv(4096)
                if data:
                    with self._lock:
                        self.read_buffer += data
                else:
                    # Connection closed
                    break
            except socket.timeout:
                continue
            except (ConnectionResetError, OSError):
                break

    def _log(self, text):
        """Append text to the log file."""
        try:
            with open(self.log_file, "a", encoding="utf-8", errors="replace") as f:
                f.write(text)
        except OSError:
            pass

    def serial_read(self, timeout=5):
        """
        Read all available serial output.

        Args:
            timeout: Max time in seconds to wait for data.

        Returns:
            Decoded string from serial output.
        """
        deadline = time.time() + timeout
        initial_size = len(self.read_buffer)
        while time.time() < deadline:
            with self._lock:
                current_size = len(self.read_buffer)
            if current_size > initial_size:
                break
            time.sleep(0.05)

        with self._lock:
            data = self.read_buffer
            self.read_buffer = b""

        text = self._clean_ansi(data.decode("utf-8", errors="replace"))
        self._log(f"[SERIAL_READ] ({timeout}s timeout):\n{text}\n")
        return text

    def serial_write(self, text):
        """
        Write text to serial input.

        Args:
            text: String to send. Newline is appended automatically.
        """
        if not text.endswith("\n"):
            text += "\n"
        self._log(f"[SERIAL_WRITE]: {text!r}\n")
        if self.sock is None:
            raise RuntimeError("Cannot write to serial: not connected")
        try:
            self.sock.sendall(text.encode())
        except OSError as e:
            raise RuntimeError(f"Failed to write to serial: {e}")

    def console_until(self, prompt, timeout=None):
        """
        Read serial output until a prompt string is found.

        Args:
            prompt: String to wait for (e.g., "$ " for shell prompt).
            timeout: Max wait time. Falls back to instance default.

        Returns:
            All serial output up to and including the prompt.
        """
        timeout = timeout or self.timeout
        deadline = time.time() + timeout
        output = b""

        while time.time() < deadline:
            with self._lock:
                if self.read_buffer:
                    chunk = self.read_buffer
                    self.read_buffer = b""
                    output += chunk
                    text = self._clean_ansi(output.decode("utf-8", errors="replace"))

                    # Check if any line contains the prompt
                    lines = text.split("\n")
                    for line in lines:
                        if prompt in line:
                            self._log(f"[CONSOLE_UNTIL] Found prompt {prompt!r} "
                                      f"({len(output)} bytes received)\n")
                            return text

            time.sleep(0.05)

        # Timeout - return what we have
        result = self._clean_ansi(output.decode("utf-8", errors="replace"))
        self._log(f"[CONSOLE_UNTIL] TIMEOUT after {timeout}s "
                  f"({len(output)} bytes received)\n")
        return result

    def wait_for_strings(self, expected_strings, timeout=None):
        """
        Wait for all expected strings to appear in serial output.

        Args:
            expected_strings: List of strings to wait for.
            timeout: Max wait time.

        Returns:
            Tuple of (found_strings, missing_strings, full_output).
        """
        timeout = timeout or self.timeout
        deadline = time.time() + timeout
        output = b""
        found = set()

        while time.time() < deadline and len(found) < len(expected_strings):
            with self._lock:
                if self.read_buffer:
                    chunk = self.read_buffer
                    self.read_buffer = b""
                    output += chunk
                    text = self._clean_ansi(output.decode("utf-8", errors="replace"))
                    for s in expected_strings:
                        if s in text:
                            found.add(s)

            time.sleep(0.05)

        full_text = self._clean_ansi(output.decode("utf-8", errors="replace"))
        missing = [s for s in expected_strings if s not in found]
        self._log(f"[WAIT_FOR_STRINGS] Found {len(found)}/{len(expected_strings)} "
                  f"strings in {timeout}s\n")
        return list(found), missing, full_text

    def send_command(self, cmd, prompt="$ ", timeout=None):
        """
        Send a shell command and wait for the response.

        Args:
            cmd: Command string to send.
            prompt: Prompt to wait for after command execution.
            timeout: Max wait time.

        Returns:
            Command output (everything between the echoed command and the next prompt).
        """
        timeout = timeout or self.timeout
        # Drain any pending data first
        with self._lock:
            self.read_buffer = b""

        # Send command
        self.serial_write(cmd)
        time.sleep(0.3)  # Brief settle time

        # Read until prompt returns
        output = self.console_until(prompt, timeout=timeout)

        # Clean output: remove ANSI codes, strip echo of command
        text = self._clean_ansi(output)
        lines = text.split("\n")

        # Filter out the echoed command line and empty lines
        filtered = []
        for line in lines:
            stripped = line.strip()
            if not stripped:
                continue
            # Skip the echoed command itself (first line after sending)
            if filtered or stripped != cmd.strip():
                filtered.append(stripped)

        result = "\n".join(filtered)

        # Remove trailing prompt (last line)
        if prompt in result:
            idx = result.rfind(prompt)
            result = result[:idx].rstrip()

        self._log(f"[SEND_COMMAND] cmd={cmd!r} result=({len(result)} chars)\n")
        return result

    def screenshot(self, path):
        """
        Take a screenshot via QEMU QMP or external tool.
        Note: requires QEMU QMP connection. Not always available.
        """
        print(f"[QEMU] Screenshot requested: {path}", file=sys.stderr)
        # Placeholder - real implementation would use QEMU screendump via QMP

    def stop(self, timeout=5):
        """Terminate QEMU process."""
        self._stop_event.set()
        if self.sock:
            try:
                self.sock.close()
            except Exception:
                pass
            self.sock = None
        if self.process:
            try:
                self.process.terminate()
                self.process.wait(timeout=timeout)
            except subprocess.TimeoutExpired:
                self.process.kill()
                self.process.wait(timeout=3)
            except Exception:
                pass
            self.process = None

    def is_alive(self):
        """Check if QEMU process is still running."""
        if self.process and self.process.poll() is None:
            return True
        return False

    @staticmethod
    def _clean_ansi(text):
        """Remove ANSI escape sequences from text."""
        ansi_pattern = re.compile(
            r'\x1b\[[0-9;]*[a-zA-Z]|\x1b\][0-9;]*[a-zA-Z].*?\x1b\\'
            r'|\x1b[\[\]()][0-9;]*[~a-zA-Z]?'
        )
        text = ansi_pattern.sub('', text)
        # Remove other control characters except newline and tab
        text = re.sub(r'[\x00-\x08\x0b\x0c\x0e-\x1f]', '', text)
        return text


# ── Test Runner ─────────────────────────────────────────────────────────

class TestRunner:
    """
    Simple test runner that runs multiple tests and reports results.
    """

    def __init__(self, log_dir=None):
        self.passed = 0
        self.failed = 0
        self.skipped = 0
        self.log_dir = log_dir or LOG_DIR
        ensure_log_dir()

    def run(self, test_fn, description=""):
        """Run a single test function."""
        name = description or test_fn.__name__
        print(f"\n{'='*60}", file=sys.stderr)
        print(f"  TEST: {name}", file=sys.stderr)
        print(f"{'='*60}", file=sys.stderr)
        try:
            result = test_fn()
            if result is True or result is None:
                self.passed += 1
                print(f"  ✓ PASS: {name}", file=sys.stderr)
            else:
                self.failed += 1
                print(f"  ✗ FAIL: {name} (returned {result})", file=sys.stderr)
        except AssertionError as e:
            self.failed += 1
            print(f"  ✗ FAIL: {name} - {e}", file=sys.stderr)
        except Exception as e:
            self.failed += 1
            print(f"  ✗ FAIL: {name} - {type(e).__name__}: {e}", file=sys.stderr)

    def skip(self, description=""):
        """Mark a test as skipped."""
        self.skipped += 1
        print(f"  - SKIP: {description}", file=sys.stderr)

    def summary(self):
        """Print test summary and return exit code."""
        total = self.passed + self.failed + self.skipped
        print(f"\n{'='*60}", file=sys.stderr)
        print(f"  RESULTS: {self.passed}/{total} passed", file=sys.stderr)
        if self.failed > 0:
            print(f"  FAILURES: {self.failed}", file=sys.stderr)
        if self.skipped > 0:
            print(f"  SKIPPED: {self.skipped}", file=sys.stderr)
        print(f"{'='*60}", file=sys.stderr)
        return 0 if self.failed == 0 else 1


def require_qemu(qemu_path=None):
    """Decorator: skip test if QEMU is not available."""
    def decorator(test_fn):
        def wrapper(*args, **kwargs):
            ok, _ = check_qemu_installed(qemu_path)
            if not ok:
                raise RuntimeError("QEMU not found. Skipping.")
            return test_fn(*args, **kwargs)
        return wrapper
    return decorator


# ── CLI entry point ─────────────────────────────────────────────────────

def run_build_and_test(args):
    """Build kernel, create image, run boot + command tests."""
    config = load_config(args.config)

    # Step 1: Build kernel
    if args.build or args.build_only:
        print("\n[STEP 1/3] Building kernel...", file=sys.stderr)
        if not build_kernel():
            print("[FAIL] Kernel build failed", file=sys.stderr)
            return 1
        if args.build_only:
            print("[DONE] Build only mode - exiting", file=sys.stderr)
            return 0

    # Step 2: Find kernel
    print("\n[STEP 2/3] Locating kernel...", file=sys.stderr)
    kernel = find_kernel()
    if not kernel:
        print("[FAIL] No kernel found. Run with --build first.", file=sys.stderr)
        return 1
    print(f"  Kernel: {kernel}", file=sys.stderr)

    # Step 3: Run tests
    print("\n[STEP 3/3] Running QEMU tests...", file=sys.stderr)

    boot_timeout = args.timeout or config.get("boot_timeout", 45)
    cmd_timeout = config.get("command_timeout", 15)
    prompt = config.get("shell_prompt", "$ ")
    expected_boot = config.get("boot_expected_strings", [])
    test_cmds = config.get("test_cmds", {})

    runner = TestRunner()

    # ── Boot test ──
    def boot_test():
        qemu = QemuHarness(
            kernel=kernel,
            smp=args.smp or config.get("qemu_smp", 1),
            timeout=boot_timeout,
            mem=config.get("qemu_memory_mb", 128),
            qemu_path=args.qemu_path,
        )
        qemu.start()
        try:
            output = qemu.console_until(prompt, timeout=boot_timeout)
            found, missing, _ = qemu.wait_for_strings(expected_boot, timeout=5)
            if missing:
                print(f"  Missing boot strings: {missing}", file=sys.stderr)
                return False
            print(f"  All {len(expected_boot)} boot strings found", file=sys.stderr)
            return True
        finally:
            qemu.stop()

    runner.run(boot_test, "Boot to shell prompt")

    # ── Command tests ──
    for cmd_name, expected_patterns in test_cmds.items():
        def make_test(cmd=cmd_name, patterns=expected_patterns):
            def test():
                qemu = QemuHarness(
                    kernel=kernel,
                    smp=args.smp or config.get("qemu_smp", 1),
                    timeout=boot_timeout + cmd_timeout + 10,
                    mem=config.get("qemu_memory_mb", 128),
                    qemu_path=args.qemu_path,
                    log_file=log_path(f"cmd_{cmd}"),
                )
                qemu.start()
                try:
                    qemu.console_until(prompt, timeout=boot_timeout)
                    output = qemu.send_command(cmd, prompt=prompt, timeout=cmd_timeout)
                    for pat in patterns:
                        if pat not in output:
                            print(f"  '{cmd}': expected '{pat}' not found", file=sys.stderr)
                            print(f"  Output: {output[:300]}", file=sys.stderr)
                            return False
                    print(f"  '{cmd}': all {len(patterns)} patterns found", file=sys.stderr)
                    return True
                finally:
                    qemu.stop()
            return test

        runner.run(make_test(), f"Command: {cmd_name}")

    return runner.summary()


def main():
    """Main CLI entry point."""
    parser = argparse.ArgumentParser(
        description="ANKH Kernel QEMU Test Harness",
        formatter_class=argparse.RawDescriptionHelpFormatter,
        epilog="""
Examples:
  # Build and run all tests
  python tests/qemu_harness.py --build

  # Run tests with existing kernel
  python tests/qemu_harness.py

  # Custom QEMU path
  python tests/qemu_harness.py --qemu-path /opt/qemu/bin/qemu-system-x86_64

  # Build only (no tests)
  python tests/qemu_harness.py --build-only

  # Custom timeout
  python tests/qemu_harness.py --timeout 60

  # Custom config
  python tests/qemu_harness.py --config my_config.json
        """,
    )
    parser.add_argument("--qemu-path", help="Path to QEMU binary")
    parser.add_argument("--timeout", type=int, default=0,
                        help="Boot timeout in seconds (default: from config, ~45)")
    parser.add_argument("--build", action="store_true",
                        help="Build kernel before testing")
    parser.add_argument("--build-only", action="store_true",
                        help="Build kernel only, skip tests")
    parser.add_argument("--smp", type=int, default=0,
                        help="Number of CPU cores (default: from config, 1)")
    parser.add_argument("--config", default=None,
                        help="Path to test config JSON (default: tests/test_config.json)")
    parser.add_argument("--list-tests", action="store_true",
                        help="List available test scripts")

    args = parser.parse_args()

    # Default config path
    if not args.config:
        default_config = os.path.join(os.path.dirname(__file__), "test_config.json")
        if os.path.exists(default_config):
            args.config = default_config

    if args.list_tests:
        test_dir = os.path.dirname(__file__)
        print("Available test scripts:")
        for f in sorted(os.listdir(test_dir)):
            if f.startswith("test_") and f.endswith(".py") and f != "run_test.py":
                print(f"  {f}")
        return 0

    # Check QEMU
    ok, qemu_bin = check_qemu_installed(args.qemu_path)
    if not ok:
        return 1
    print(f"[INFO] QEMU: {qemu_bin}", file=sys.stderr)

    return run_build_and_test(args)


if __name__ == "__main__":
    sys.exit(main())