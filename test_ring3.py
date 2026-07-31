#!/usr/bin/env python3
"""Launch ring3_syscall test via QEMU TCP serial."""
import subprocess
import time
import threading
import socket

QEMU = r"C:\Program Files\qemu\qemu-system-x86_64.exe"
ISO = r"E:\vmtest\kerneltest1\ankh_new.iso"
PORT = 4447

def main():
    print("=== Ring-3 Syscall Test ===\n")

    proc = subprocess.Popen(
        [QEMU, "-cdrom", ISO, "-m", "128M", "-nographic",
         "-serial", f"tcp:127.0.0.1:{PORT},server,nowait",
         "-no-reboot", "-machine", "q35"],
        stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL,
    )

    print(f"QEMU started (PID: {proc.pid})")
    print("Waiting for boot (12s)...")
    time.sleep(12)

    # Connect to serial
    sock = socket.socket(socket.AF_INET, socket.SOCK_STREAM)
    sock.settimeout(3)
    try:
        sock.connect(("127.0.0.1", PORT))
    except Exception as e:
        print(f"Connection failed: {e}")
        proc.kill()
        return

    print("Connected to serial!\n")

    # Flush boot output
    time.sleep(0.5)
    try:
        while True:
            data = sock.recv(4096)
            if not data:
                break
    except socket.timeout:
        pass

    def send_cmd(cmd):
        """Send command character by character to avoid echo issues."""
        for ch in cmd:
            sock.sendall(ch.encode())
            time.sleep(0.03)
        sock.sendall(b"\r\n")
        time.sleep(0.3)

    def read_response(timeout=3):
        """Read response from serial."""
        sock.settimeout(timeout)
        response = b""
        try:
            while True:
                chunk = sock.recv(4096)
                if not chunk:
                    break
                response += chunk
        except socket.timeout:
            pass
        return response.decode("utf-8", errors="replace")

    # Send ring3_syscall command
    print(">>> ring3_syscall")
    send_cmd("ring3_syscall")

    # Wait for ring-3 test to complete
    print("Waiting for ring-3 test (8s)...")
    time.sleep(8)

    # Read all output
    response = read_response(timeout=2)

    # Print clean output
    print("\n=== Ring-3 Test Output ===\n")
    for line in response.split("\n"):
        s = line.strip()
        if not s:
            continue
        if "\x1b" in s or "GNU GRUB" in s or "(qemu)" in s or "SeaBIOS" in s:
            continue
        if s.startswith("Booting") or s.startswith("iPXE"):
            continue
        print(f"  {s}")

    # Check results
    if "PASS" in response:
        pass_count = response.count("PASS")
        print(f"\n  Tests with PASS: {pass_count}")
    if "COMPLETE" in response:
        print(f"  Ring-3 test completed successfully!")

    print("\n=== Test complete ===")
    proc.kill()
    print("QEMU terminated.")

if __name__ == "__main__":
    main()
