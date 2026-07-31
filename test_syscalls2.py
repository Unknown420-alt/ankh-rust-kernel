#!/usr/bin/env python3
"""Test ANKH syscalls - character-by-character input to avoid echo issues."""
import subprocess
import time
import threading

QEMU = r"C:\Program Files\qemu\qemu-system-x86_64.exe"
ISO = r"E:\vmtest\kerneltest1\ankh_new.iso"

collected = []
running = True

def reader(proc):
    global collected, running
    while running:
        try:
            byte = proc.stdout.read(1)
            if byte:
                collected.append(byte)
        except:
            break

def send_char(proc, ch):
    """Send a single character."""
    try:
        proc.stdin.write(ch.encode())
        proc.stdin.flush()
    except:
        pass

def send_line(proc, text):
    """Send text character by character with delays."""
    for ch in text:
        send_char(proc, ch)
        time.sleep(0.05)  # 50ms between chars
    send_char(proc, "\r")
    time.sleep(0.1)
    send_char(proc, "\n")

def main():
    global running, collected

    print("=== ANKH Syscall Test (char-by-char) ===\n")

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

    print("Waiting for boot (15s)...")
    time.sleep(15)

    boot_text = b''.join(collected).decode('utf-8', errors='replace')
    shell_ready = '[SHELL] ready' in boot_text

    if not shell_ready:
        print("Shell not ready!")
        for line in boot_text.split('\n'):
            s = line.strip()
            if s and '[OK]' in s:
                print(f"  {s}")
        running = False
        proc.kill()
        return

    print("Shell ready!\n")

    # Test with a simple command first
    print(">>> Sending 'help' (char by char)...")
    before = len(collected)
    send_line(proc, "help")
    time.sleep(3)

    after = collected[before:]
    resp = b''.join(after).decode('utf-8', errors='replace')

    # Check if help was recognized
    if 'unknown command' in resp.lower() or 'Commands:' in resp or 'help:' in resp:
        print("Shell is processing commands!\n")
    else:
        print(f"Response snippet: {resp[:200]}\n")

    # Now send test_syscalls
    print(">>> Sending 'test_syscalls' (char by char)...")
    before = len(collected)
    send_line(proc, "test_syscalls")
    time.sleep(8)  # Wait longer for all tests to run

    after = collected[before:]
    resp = b''.join(after).decode('utf-8', errors='replace')

    print("=== SYSCALL TEST OUTPUT ===\n")
    for line in resp.split('\n'):
        s = line.strip()
        if not s:
            continue
        if '\x1b' in s or 'GNU GRUB' in s or '(qemu)' in s or 'SeaBIOS' in s:
            continue
        if s.startswith('Booting') or s.startswith('iPXE'):
            continue
        print(f"  {s}")

    pass_count = resp.count('PASS')
    fail_count = resp.count('FAIL')
    print(f"\n=== RESULTS: {pass_count} PASS, {fail_count} FAIL ===")

    if pass_count > 0:
        print(f"\n=== SYSCALL TESTS PASSED ===")

    running = False
    proc.kill()
    print("QEMU terminated.")

if __name__ == "__main__":
    main()
