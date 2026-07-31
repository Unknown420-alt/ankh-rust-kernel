import subprocess, time, re, ctypes
from ctypes import wintypes

proc = subprocess.Popen(
    [r"C:\Program Files\QEMU\qemu-system-x86_64.exe",
     "-kernel", r"D:\kerneltest1\ankh.bin",
     "-m", "128",
     "-nographic",
     "-no-reboot",
     "-display", "none",
     "-accel", "tcg",
     "-serial", "stdio",
     "-monitor", "none"],
    stdin=subprocess.PIPE,
    stdout=subprocess.PIPE,
    stderr=subprocess.PIPE,
    bufsize=0
)

kernel32 = ctypes.windll.kernel32
import msvcrt

def read_all_bytes(timeout=0.3):
    handle = msvcrt.get_osfhandle(proc.stdout.fileno())
    result = b""
    start = time.time()
    while time.time() - start < timeout:
        avail = wintypes.DWORD()
        if kernel32.PeekNamedPipe(handle, None, 0, None, ctypes.byref(avail), None) and avail.value > 0:
            chunk = proc.stdout.read(avail.value)
            if chunk:
                result += chunk
            else:
                break
        else:
            time.sleep(0.01)
    return result

def clean(b):
    t = b.decode('utf-8', errors='replace')
    t = re.sub(r'\x1b\[[0-9;]*[a-zA-Z?\[]', '', t)
    return t

# Wait for boot to complete
time.sleep(7)

# Read all pending boot output
boot = clean(read_all_bytes(1.0))
print("=" * 60)
print("ANKH KERNEL BOOT")
print("=" * 60)
for line in boot.split('\n'):
    l = line.strip()
    if l:
        print(f"  {l}")

# Now send one command at a time with individual character delivery
def shell_cmd(cmd, delay_after=3.0):
    # Clear any pending data
    read_all_bytes(0.1)
    for ch in cmd:
        proc.stdin.write(ch.encode())
        proc.stdin.flush()
        time.sleep(0.01)
    # Send \r to execute
    proc.stdin.write(b'\r')
    proc.stdin.flush()
    # Wait for shell to process
    time.sleep(delay_after)
    raw = read_all_bytes(1.0)
    return clean(raw)

print("\n" + "=" * 60)
print("LIVE COMMANDS")
print("=" * 60)

cmd = "echo hello world from ANKH"
print(f"\n>>> {cmd}")
out = shell_cmd(cmd)
for l in out.split('\n'):
    l = l.strip()
    if l:
        print(f"  {l}")

cmd = "mkdir mydir"
print(f"\n>>> {cmd}")
out = shell_cmd(cmd)
for l in out.split('\n'):
    l = l.strip()
    if l:
        print(f"  {l}")

cmd = "ls"
print(f"\n>>> {cmd}")
out = shell_cmd(cmd)
for l in out.split('\n'):
    l = l.strip()
    if l:
        print(f"  {l}")

proc.terminate()
print("\nDone.")