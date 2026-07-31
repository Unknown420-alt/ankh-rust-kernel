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

def drain(timeout=1.5):
    handle = msvcrt.get_osfhandle(proc.stdout.fileno())
    result = b""
    start = time.time()
    while time.time() - start < timeout:
        avail = wintypes.DWORD()
        if kernel32.PeekNamedPipe(handle, None, 0, None, ctypes.byref(avail), None) and avail.value > 0:
            chunk = proc.stdout.read(avail.value)
            if chunk: result += chunk
        else:
            time.sleep(0.01)
    return result

def clean(b):
    t = b.decode('utf-8', errors='replace')
    t = re.sub(r'\x1b\[[0-9;]*[a-zA-Z?\[]', '', t)
    return t

time.sleep(8)
boot = clean(drain(1.0))
print("Boot captured")

def send(cmd):
    drain(0.1)
    proc.stdin.write((cmd + '\r').encode())
    proc.stdin.flush()
    time.sleep(2.0)
    return clean(drain(1.5))

print("\n" + "=" * 60)
print("INTERACTIVE COMMANDS")
print("=" * 60)

tests = [
    ("echo hello world from ANKH", "echo hello world from ANKH"),
    ("mkdir mydir", "mkdir mydir"),
    ("touch note.txt", "touch note.txt"),
    ("write file", "echo ANKH kernel works great > note.txt"),
    ("cat file", "cat note.txt"),
    ("ls", "ls"),
    ("help", "help"),
    ("version", "version"),
    ("cpu", "cpu"),
    ("mem", "mem"),
    ("ps", "ps"),
]

for label, cmd in tests:
    print(f"\n>>> {cmd}")
    r = send(cmd)
    for l in r.split('\n'):
        l = l.strip()
        if l:
            print(f"  {l}")

proc.terminate()
print("\n" + "=" * 60)
print("ALL TESTS COMPLETE")
print("=" * 60)