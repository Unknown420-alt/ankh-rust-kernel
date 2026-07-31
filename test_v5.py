import subprocess, time, re, ctypes
from ctypes import wintypes

proc = subprocess.Popen(
    [r"C:\Program Files\QEMU\qemu-system-x86_64.exe",
     "-kernel", r"D:\kerneltest1\ankh.bin",
     "-m", "128", "-nographic", "-no-reboot", "-display", "none",
     "-accel", "tcg", "-serial", "stdio", "-monitor", "none"],
    stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=subprocess.PIPE, bufsize=0
)

kernel32 = ctypes.windll.kernel32
import msvcrt

def read_bytes(timeout=0.3):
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
            time.sleep(0.01)
    return result

def clean(b):
    t = b.decode('utf-8', errors='replace')
    t = re.sub(r'\x1b\[[0-9;]*[a-zA-Z?\[]', '', t)
    return t

time.sleep(7)
boot = clean(read_bytes(1.0))
print("=" * 60)
print("ANKH KERNEL BOOT")
print("=" * 60)
for line in boot.split('\n'):
    l = line.strip()
    if l: print(f"  {l}")

def shell_cmd(cmd, wait=2.0):
    read_bytes(0.1)
    proc.stdin.write((cmd + '\r').encode())
    proc.stdin.flush()
    time.sleep(wait)
    return clean(read_bytes(1.0))

print("\n" + "=" * 60)
print("LIVE SHELL COMMANDS")
print("=" * 60)

tests = [
    ("echo hello world from ANKH", "echo hello world from ANKH"),
    ("mkdir mydir", "mkdir mydir"),
    ("touch file", "touch mydir/hello.txt"),
    ("ls mydir", "ls mydir"),
    ("write file", "echo ANKH kernel works > mydir/hello.txt"),
    ("cat file", "cat mydir/hello.txt"),
    ("ls root", "ls"),
    ("help", "help"),
    ("version", "version"),
    ("cpu", "cpu"),
    ("mem", "mem"),
]

for label, cmd in tests:
    print(f"\n>>> {cmd}")
    out = shell_cmd(cmd)
    for l in out.split('\n'):
        l = l.strip()
        if l: print(f"  {l}")

proc.terminate()
print("\n" + "=" * 60)
print("ALL TESTS COMPLETE")
print("=" * 60)