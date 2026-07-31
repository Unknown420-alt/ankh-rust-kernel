#!/usr/bin/env python3
"""Test keyboard input by taking QEMU screenshots after sending keystrokes."""
import socket, time, subprocess, os, json

QEMU = r"C:\Program Files\qemu\qemu-system-x86_64.exe"
ISO = r"E:\vmtest\kerneltest1\ankh_gp_fix.iso"
QMP_PORT = 4451
SCREENSHOT_DIR = r"E:\vmtest\kerneltest1\screenshots"

os.makedirs(SCREENSHOT_DIR, exist_ok=True)

proc = subprocess.Popen([
    QEMU, "-cdrom", ISO, "-m", "128",
    "-display", "sdl",
    "-no-reboot",
    "-qmp", f"tcp:127.0.0.1:{QMP_PORT},server,nowait",
])
print(f"QEMU started with display (PID {proc.pid})")
time.sleep(3)

# Connect QMP
sock = socket.socket(socket.AF_INET, socket.SOCK_STREAM)
sock.settimeout(5)
for i in range(5):
    try:
        sock.connect(("127.0.0.1", QMP_PORT))
        sock.recv(4096)  # greeting
        sock.sendall(b'{"execute":"qmp_capabilities"}\n')
        sock.recv(4096)  # response
        print("QMP connected")
        break
    except:
        time.sleep(1)
else:
    print("Cannot connect QMP"); proc.terminate(); exit(1)

def send_key(key):
    cmd = json.dumps({"execute": "sendkey", "arguments": {"key": key, "hold-time": 50}}) + "\n"
    sock.sendall(cmd.encode())
    time.sleep(0.1)

def screenshot(name):
    path = f"{SCREENSHOT_DIR}/{name}.ppm"
    cmd = json.dumps({"execute": "screendump", "arguments": {"filename": path}}) + "\n"
    try:
        sock.sendall(cmd.encode())
        time.sleep(0.3)
    except:
        pass
    print(f"  Screenshot: {path}")

# Wait for boot
print("Waiting for boot...")
time.sleep(10)
screenshot("01_boot")

# Type "help"
print("\nTyping 'help'...")
for ch in "help":
    send_key(ch)
send_key("ret")
time.sleep(2)
screenshot("02_help")

# Type "uptime"
print("Typing 'uptime'...")
for ch in "uptime":
    send_key(ch)
send_key("ret")
time.sleep(2)
screenshot("03_uptime")

# Type "version"
print("Typing 'version'...")
for ch in "version":
    send_key(ch)
send_key("ret")
time.sleep(2)
screenshot("04_version")

# Type "ps"
print("Typing 'ps'...")
for ch in "ps":
    send_key(ch)
send_key("ret")
time.sleep(2)
screenshot("05_ps")

# Type "mem"
print("Typing 'mem'...")
for ch in "mem":
    send_key(ch)
send_key("ret")
time.sleep(2)
screenshot("06_mem")

# Type "ls"
print("Typing 'ls'...")
for ch in "ls":
    send_key(ch)
send_key("ret")
time.sleep(2)
screenshot("07_ls")

# Type "ai"
print("Typing 'ai'...")
for ch in "ai":
    send_key(ch)
send_key("ret")
time.sleep(2)
screenshot("08_ai")

sock.close()
proc.terminate()
proc.wait(5)
print("\n[DONE] Screenshots in:", SCREENSHOT_DIR)
