#!/usr/bin/env python3
"""Test keyboard input via QMP. QMP connected in first attempt."""
import socket, time, subprocess, os, json

QEMU = r"C:\Program Files\qemu\qemu-system-x86_64.exe"
ISO = r"E:\vmtest\kerneltest1\ankh_gp_fix.iso"
SERIAL_LOG = r"E:\vmtest\kerneltest1\test_serial.log"
QMP_PORT = 4449

if os.path.exists(SERIAL_LOG):
    os.remove(SERIAL_LOG)

proc = subprocess.Popen([
    QEMU, "-cdrom", ISO, "-m", "128",
    "-chardev", f"file,id=s0,path={SERIAL_LOG}",
    "-serial", "chardev:s0",
    "-display", "none", "-no-reboot",
    "-qmp", f"tcp:127.0.0.1:{QMP_PORT},server,nowait",
])
print(f"QEMU started (PID {proc.pid})")
time.sleep(3)

# Connect QMP with retries
sock = None
for i in range(5):
    try:
        sock = socket.socket(socket.AF_INET, socket.SOCK_STREAM)
        sock.settimeout(5)
        sock.connect(("127.0.0.1", QMP_PORT))
        data = sock.recv(4096)
        print(f"QMP greeting received ({len(data)} bytes)")
        sock.sendall(b'{"execute":"qmp_capabilities"}\n')
        data = sock.recv(4096)
        print(f"QMP ready")
        break
    except Exception as e:
        print(f"QMP attempt {i+1}: {e}")
        time.sleep(1)
        if sock: sock.close(); sock = None

if not sock:
    print("FATAL: Cannot connect QMP")
    proc.terminate(); exit(1)

def send_key(key):
    try:
        cmd = json.dumps({"execute": "sendkey", "arguments": {"key": key, "hold-time": 50}}) + "\n"
        sock.sendall(cmd.encode())
        time.sleep(0.1)
    except:
        pass

def read_serial():
    try:
        with open(SERIAL_LOG, 'r', errors='replace') as f:
            return f.read()
    except:
        return ""

def show(n=12):
    lines = read_serial().strip().split('\n')
    for l in lines[-n:]:
        print(f"  {l}")

# Wait for boot
print("Waiting for boot...")
time.sleep(8)
log = read_serial()
if "[SHELL] cwd set" in log:
    print(">> Shell ready!")
else:
    print(">> Boot incomplete"); show(5); proc.terminate(); exit(1)

# Test commands
for cmd in ["help", "uptime", "version", "ps", "mem", "ls"]:
    print(f"\n--- '{cmd}' ---")
    for ch in cmd:
        send_key(ch)
    send_key("ret")
    time.sleep(2)
    show(12)

try:
    sock.close()
except:
    pass
proc.terminate()
proc.wait(5)
print("\n[DONE]")
