#!/usr/bin/env python3
"""Test keyboard with QMP - check if QEMU stays alive."""
import socket, time, subprocess, os, json

QEMU = r"C:\Program Files\qemu\qemu-system-x86_64.exe"
ISO = r"E:\vmtest\kerneltest1\ankh_gp_fix.iso"
QMP_PORT = 4452

proc = subprocess.Popen([
    QEMU, "-cdrom", ISO, "-m", "128",
    "-display", "sdl",
    "-no-reboot",
    "-qmp", f"tcp:127.0.0.1:{QMP_PORT},server,nowait",
])
print(f"QEMU started (PID {proc.pid})")
time.sleep(4)

# Check if QEMU is alive
poll = proc.poll()
print(f"QEMU poll: {poll} (None=running)")

if poll is not None:
    print("QEMU already exited!")
    exit(1)

# Connect QMP
sock = socket.socket(socket.AF_INET, socket.SOCK_STREAM)
sock.settimeout(5)
sock.connect(("127.0.0.1", QMP_PORT))
greeting = sock.recv(4096).decode()
sock.sendall(b'{"execute":"qmp_capabilities"}\n')
resp = sock.recv(4096).decode()
print("QMP connected")

# Check QEMU still alive
poll = proc.poll()
print(f"QEMU poll after QMP connect: {poll}")

# Wait for boot
print("Waiting for boot...")
time.sleep(8)

# Check QEMU still alive
poll = proc.poll()
print(f"QEMU poll after boot wait: {poll}")

if poll is not None:
    print("QEMU exited during boot!")
    exit(1)

# Try sending a single key
print("Sending single key 'a'...")
try:
    cmd = json.dumps({"execute": "sendkey", "arguments": {"key": "a", "hold-time": 50}}) + "\n"
    sock.sendall(cmd.encode())
    print("Key sent successfully")
    time.sleep(1)
    
    # Check QEMU
    poll = proc.poll()
    print(f"QEMU poll after key: {poll}")
    
    # Try screenshot
    cmd = json.dumps({"execute": "screendump", "arguments": {"filename": "E:/vmtest/kerneltest1/screenshot1.ppm"}}) + "\n"
    sock.sendall(cmd.encode())
    time.sleep(1)
    print("Screenshot taken")
    
except Exception as e:
    print(f"Error: {e}")
    poll = proc.poll()
    print(f"QEMU poll after error: {poll}")

sock.close()
proc.terminate()
proc.wait(5)
print("Done")
