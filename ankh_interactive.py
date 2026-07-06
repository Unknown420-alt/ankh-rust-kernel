"""
ANKH Interactive Shell - PTY-based serial I/O
Uses QEMU -serial pty which creates a named pipe on Windows.
We connect to it, send bytes, and read responses.
"""
import subprocess, time, os, re, sys, ctypes

LOG = r"D:\kerneltest1\serial.log"
for p in subprocess.run(["taskkill", "/F", "/IM", "qemu-system-x86_64.exe"], capture_output=True).stdout: pass
time.sleep(1)
if os.path.exists(LOG): os.remove(LOG)

# Launch QEMU with PTY serial
proc = subprocess.Popen(
    [r"C:\Program Files\qemu\qemu-system-x86_64.exe",
     "-cdrom", r"D:\kerneltest1\ankh_boot3.iso",
     "-m", "128", "-nographic",
     "-serial", "pty",
     "-display", "none", "-no-reboot", "-no-shutdown"],
    stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=subprocess.PIPE
)

# Read QEMU stdout to find PTY path
print("Waiting for QEMU to report PTY...")
pty_path = None
start = time.time()
while time.time() - start < 10:
    line = proc.stdout.readline().decode('utf-8', errors='replace').strip()
    if 'chardev' in line.lower() or 'pipe' in line.lower() or '\\\\.\\' in line or '/dev/' in line:
        print(f"QEMU: {line}")
        # Extract path
        import re as re2
        m = re2.search(r'(\\\\\.\\pipe\\[^\s]+|/dev/pts/\d+)', line)
        if m:
            pty_path = m.group(1)
            break
    if line:
        print(f"QEMU: {line}")

if not pty_path:
    print("No PTY found. QEMU may not support -serial pty on this version.")
    proc.terminate()
    sys.exit(1)

print(f"PTY: {pty_path}")

# Connect to PTY
try:
    # Try as file (Windows named pipe)
    if pty_path.startswith('\\\\'):
        f = open(pty_path, 'r+b', buffering=0)
    else:
        f = open(pty_path, 'r+b', buffering=0)
    print("Connected to PTY.")
except Exception as e:
    print(f"Cannot open PTY: {e}")
    proc.terminate()
    sys.exit(1)

print("Waiting 28s for kernel boot...")
time.sleep(28)

# Read boot output
f.flush()
boot = f.read(16384).decode('utf-8', errors='replace')
boot = re.sub(r'\x1b\[[0-9;]*[A-Za-z]', '', boot)
boot = re.sub(r'\x1b\[\?25[hl]', '', boot)
boot = re.sub(r'\x1b\[2J', '', boot)
idx = boot.find('Running!')
if idx >= 0:
    print(boot[idx:idx+200])

# Interactive loop
print("\n=== ANKH Shell Interactive ===\n")
try:
    while True:
        cmd = input("ANKH> ")
        f.write((cmd + "\n").encode())
        f.flush()
        time.sleep(2)
        resp = f.read(4096).decode('utf-8', errors='replace')
        resp = re.sub(r'\x1b\[[0-9;]*[A-Za-z]', '', resp)
        resp = re.sub(r'\x1b\[\?25[hl]', '', resp)
        resp = re.sub(r'\x1b\[2J', '', resp)
        for line in resp.split('\n'):
            s = line.strip()
            if s and s != '/ $':
                print(f"  {s}")
except (KeyboardInterrupt, EOFError):
    pass

f.close()
proc.terminate()
proc.wait(timeout=5)
print("\nDone.")
