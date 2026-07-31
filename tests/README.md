# ANKH Kernel QEMU Test Suite

Automated test harness for the ANKH kernel using QEMU serial console interaction.

## Prerequisites

- **QEMU** (qemu-system-x86_64) — [Download](https://www.qemu.org/download/#windows)
- **Python 3.6+** — stdlib only, no external packages required
- **Rust toolchain** — for building the kernel (`cargo build --release`)

## Quick Start

```bash
# Build kernel and run all tests
python tests/qemu_harness.py --build

# Run tests with existing kernel (skip build)
python tests/qemu_harness.py

# Windows PowerShell
.\tests\run_tests.ps1 -Build
```

## Test Structure

```
tests/
├── qemu_harness.py      # Main harness: QemuHarness class + CLI entry point
├── run_test.py           # Legacy test runner (runs individual test scripts)
├── run_tests.ps1         # Windows PowerShell runner
├── test_config.json      # Expected boot strings, timeouts, command patterns
├── test_boot.py          # Boot verification tests
├── test_commands.py      # Shell command output tests
├── test_smp.py           # Multi-core boot tests
├── test_syscalls.py      # Syscall interface tests
├── __init__.py           # Package marker
├── README.md             # This file
└── logs/                 # Per-run log files (auto-created)
    ├── 20260302_103000_qemu_harness.log
    ├── 20260302_103015_cmd_help.log
    └── ...
```

## CLI Usage

```
python tests/qemu_harness.py [options]

Options:
  --build              Build kernel before running tests
  --build-only         Build kernel only, skip tests
  --qemu-path PATH     Path to QEMU binary (auto-detect if omitted)
  --timeout N          Boot timeout in seconds (default: 45 from config)
  --smp N              Number of CPU cores (default: 1)
  --config PATH        Path to test config JSON
  --list-tests         List available test scripts
  --help               Show help message
```

### Examples

```bash
# Custom QEMU path
python tests/qemu_harness.py --qemu-path /opt/qemu/bin/qemu-system-x86_64

# Extended timeout for slow systems
python tests/qemu_harness.py --timeout 90

# Build only (no tests)
python tests/qemu_harness.py --build-only

# Custom config
python tests/qemu_harness.py --config my_config.json
```

## Running Individual Test Scripts

```bash
# Using the legacy runner
python tests/run_test.py tests/test_boot.py
python tests/run_test.py tests/test_commands.py --timeout 60

# Direct execution (each test script is standalone)
python tests/test_boot.py
python tests/test_commands.py
```

## How It Works

1. **Build**: `cargo build --release` compiles the kernel for `x86_64-unknown-none`
2. **Launch**: QEMU starts with `-kernel` (PVH boot) and serial over TCP
3. **Connect**: Harness connects to QEMU's serial console via TCP socket
4. **Wait**: Reads serial output until expected boot strings appear
5. **Interact**: Sends shell commands, captures and validates output
6. **Log**: All serial I/O is logged to `tests/logs/` for debugging
7. **Report**: Exit code 0 = all pass, non-zero = failures

## Adding New Tests

### 1. Add Command Patterns to Config

Edit `tests/test_config.json`:

```json
{
    "test_cmds": {
        "mycommand": [
            "expected output string 1",
            "expected output string 2"
        ]
    }
}
```

The harness will automatically:
- Boot QEMU
- Send `mycommand\n`
- Wait for the shell prompt
- Check all expected strings appear in output
- Log everything to `tests/logs/`

### 2. Create a Standalone Test Script

Create `tests/test_myfeature.py`:

```python
#!/usr/bin/env python3
"""Test my feature description."""

import sys
import os
sys.path.insert(0, os.path.dirname(os.path.dirname(os.path.abspath(__file__))))

from tests.qemu_harness import QemuHarness, TestRunner, find_kernel


def test_my_feature():
    kernel = find_kernel()
    if not kernel:
        return True  # soft skip

    qemu = QemuHarness(kernel=kernel, timeout=60)
    qemu.start()
    try:
        # Wait for shell prompt
        output = qemu.console_until("$ ", timeout=40)

        # Send command and check output
        result = qemu.send_command("mycommand", timeout=15)
        assert "expected" in result, f"Missing 'expected' in: {result[:200]}"
        return True
    finally:
        qemu.stop()


if __name__ == "__main__":
    runner = TestRunner()
    runner.run(test_my_feature, "My feature test")
    sys.exit(runner.summary())
```

### 3. Register in the Runner

Add to `tests/run_tests.ps1` or call directly:

```bash
python tests/test_myfeature.py
```

## Test Patterns

| Pattern | What it tests | Expected output |
|---------|--------------|-----------------|
| Boot | Kernel boots to shell | `[BOOT]`, `[KERNEL]`, `$ ` |
| help | Help command lists commands | `ls`, `cd`, `echo`, `exit` |
| cpu | CPU feature detection | `TSC`, `APIC`, `SSE` |
| mem | Memory info | `Memory:` |
| version | OS version | `v0.1.0` |
| uptime | System uptime | `uptime:` |
| pwd | Working directory | `/` |
| SMP | Multi-core boot | `[SMP]`, `APIC` |
| Syscalls | Syscall interface | `PASS` |

## Troubleshooting

### "QEMU not found"

Install QEMU or specify path:
```bash
python tests/qemu_harness.py --qemu-path "C:\Program Files\QEMU\qemu-system-x86_64.exe"
```

### "No kernel found"

Build first:
```bash
python tests/qemu_harness.py --build
```

### Tests hang or timeout

- Increase timeout: `--timeout 90`
- Check QEMU is working: `qemu-system-x86_64 --version`
- Check kernel builds: `cargo build --release`
- Check logs in `tests/logs/` for serial output

### Log files

Each test run creates timestamped logs in `tests/logs/`:
```
20260302_103000_qemu_harness.log   # Full harness run
20260302_103015_cmd_help.log       # Individual command test
```

## Exit Codes

| Code | Meaning |
|------|---------|
| 0 | All tests passed |
| 1 | One or more tests failed |
| 2 | QEMU not found |
| 3 | Kernel not found / build failed |