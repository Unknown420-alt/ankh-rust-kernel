#!/usr/bin/env python3
"""Test ANKH kernel shell commands via TCP serial console."""
import socket
import time
import subprocess
import sys
import os

QEMU = r"C:\Program Files\qemu\qemu-system-x86_64.exe"
ISO = r"E:\vmtest\kerneltest1\ankh_new.iso"
PORT = 4445

def main():
    print("=== ANKH Shell Test ===")

    # Start QEMU
    print("Starting QEMU...")
    proc = subprocess.Popen([
        QEMU,
        "-cdrom", ISO,
        "-m", "128M",
        "-nographic",
        "-serial", f"tcp:127.0.0.1:{PORT},server,nowait",
        "-no-reboot",
        "-machine", "q35"
    ], stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)

    print(f"QEMU started (PID: {proc.pid}), waiting for boot...")
    time.sleep(12)

    # Connect
    print("Connecting to serial console...")
    sock = socket.socket(socket.AF_INET, socket.SOCK_STREAM)
    sock.settimeout(5)
    try:
        sock.connect(("127.0.0.1", PORT))
    except Exception as e:
        print(f"Connection failed: {e}")
        proc.kill()
        return

    print("Connected!\n")

    # Flush initial output
    time.sleep(0.5)
    try:
        while True:
            data = sock.recv(4096)
            if not data:
                break
    except socket.timeout:
        pass

    def send_cmd(cmd):
        print(f">>> {cmd}")
        sock.sendall((cmd + "\r\n").encode())
        time.sleep(1.0)
        response = ""
        try:
            while True:
                chunk = sock.recv(4096)
                if not chunk:
                    break
                response += chunk.decode("utf-8", errors="replace")
        except socket.timeout:
            pass
        # Clean up ANSI escape sequences for readability
        clean = response.replace("\x1b[?7l", "").replace("\x1b[2J", "")
        for line in clean.split("\n"):
            stripped = line.strip()
            if stripped:
                print(f"  {stripped}")
        return response

    # Run test commands
    commands = [
        "help",
        "ls",
        "uname",
        "whoami",
        "version",
        "mem",
        "ps",
        "uptime",
        "hostname",
        "cat /welcome.txt",
        "echo hello world",
        "mkdir testdir",
        "ls",
        "rm testdir",
        "ls",
    ]

    for cmd in commands:
        send_cmd(cmd)
        time.sleep(0.2)

    print("\n=== All tests complete ===")

    sock.close()
    proc.kill()
    print("QEMU terminated.")

if __name__ == "__main__":
    main()
