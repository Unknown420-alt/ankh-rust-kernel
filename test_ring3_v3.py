#!/usr/bin/env python3
"""Launch ring3_syscall test — longer boot wait."""
import subprocess
import time
import threading

QEMU = r"C:\Program Files\qemu\qemu-system-x86_64.exe"
ISO = r"E:\vmtest\kerneltest1\ankh_new.iso"

output_lines = []
running = True

def reader(proc):
    global running
    buf = b""
    while running:
        try:
            byte = proc.stdout.read(1)
            if byte:
                buf += byte
                if byte == b'\n' or byte == b'\r':
                    line = buf.decode('utf-8', errors='replace').strip()
                    if line:
                        output_lines.append(line)
                        if any(k in line for k in ['PASS', 'FAIL', 'R3_SYSCALL', 'ring3', 'COMPLETE', 'PANIC', 'Launching', 'Loading', 'Entering', 'blob', 'SHELL']):
                            print(f"  >> {line}")
                    buf = b""
        except:
            break

def main():
    global running

    print("=== Ring-3 Syscall Test ===\n")

    proc = subprocess.Popen(
        [QEMU, "-cdrom", ISO, "-m", "128M", "-nographic",
         "-serial", "stdio", "-no-reboot", "-machine", "q35"],
        stdin=subprocess.PIPE,
        stdout=subprocess.PIPE,
        stderr=subprocess.DEVNULL,
    )

    print(f"QEMU started (PID: {proc.pid})")

    t = threading.Thread(target=reader, args=(proc,), daemon=True)
    t.start()

    # Wait longer for boot + TUI to fully initialize
    print("Waiting for boot (20s)...")
    time.sleep(20)

    shell_ready = any('[SHELL] ready' in line for line in output_lines)
    print(f"Shell ready: {shell_ready}")

    if not shell_ready:
        # Try anyway
        print("Attempting command anyway...")

    print("\n>>> Sending 'ring3_syscall'...\n")

    # Send command
    cmd = "ring3_syscall"
    for ch in cmd:
        try:
            proc.stdin.write(ch.encode())
            proc.stdin.flush()
        except:
            pass
        time.sleep(0.05)
    try:
        proc.stdin.write(b"\r\n")
        proc.stdin.flush()
    except:
        pass

    # Wait for ring-3 test
    print("Waiting for ring-3 test (10s)...")
    time.sleep(10)

    print("\n=== Ring-3 Test Output ===\n")
    # Print lines after the ring3_syscall command
    found_cmd = False
    for line in output_lines:
        if 'ring3_syscall' in line.lower():
            found_cmd = True
            continue
        if found_cmd:
            if not line:
                continue
            if any(skip in line for skip in ['GNU GRUB', 'SeaBIOS', 'iPXE', 'Booting from']):
                continue
            if '\x1b' in line:
                continue
            print(f"  {line}")

    # Summary
    pass_count = sum(1 for l in output_lines if 'PASS' in l and 'R3_SYSCALL' in l)
    fail_count = sum(1 for l in output_lines if 'FAIL' in l and 'R3_SYSCALL' in l)
    complete = any('COMPLETE' in l for l in output_lines)

    print(f"\n=== Summary ===")
    print(f"  Ring-3 PASS: {pass_count}")
    print(f"  Ring-3 FAIL: {fail_count}")
    print(f"  Completed: {complete}")

    if pass_count > 0 and complete:
        print(f"\n=== RING-3 SYSCALL TEST PASSED ===")

    running = False
    proc.kill()
    print("QEMU terminated.")

if __name__ == "__main__":
    main()
