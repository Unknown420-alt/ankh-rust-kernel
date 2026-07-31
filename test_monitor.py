import subprocess, time, re, ctypes
from ctypes import wintypes

proc = subprocess.Popen(
    [r"C:\Program Files\QEMU\qemu-system-x86_64.exe",
     "-kernel", r"D:\kerneltest1\ankh.bin",
     "-m", "128", "-nographic", "-no-reboot", "-display", "none",
     "-accel", "tcg"],
    stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=subprocess.PIPE, bufsize=0
)

kernel32 = ctypes.windll.kernel32
import msvcrt

def read_bytes(timeout=0.5):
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
boot = clean(read_bytes(1.0))

# In nographic mode without -monitor none, Ctrl-A c switches to QEMU monitor
# But we can type directly since it's a pipe

# Let's just dump everything after boot for 5 seconds
print("=== READING 5 SECONDS OF SERIAL OUTPUT ===")
time.sleep(5)
raw = read_bytes(2.0)
print(repr(raw[:200]))
print(clean(raw))

proc.terminate()