import subprocess, time, ctypes
from ctypes import wintypes

proc = subprocess.Popen(
    [r"C:\Program Files\QEMU\qemu-system-x86_64.exe",
     "-kernel", r"D:\kerneltest1\ankh.bin",
     "-m", "128", "-nographic", "-no-reboot", "-display", "none",
     "-accel", "tcg", "-serial", "stdio", "-monitor", "none"],
    stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=subprocess.PIPE, bufsize=0
)

kernel32 = ctypes.windll.kernel32
import msvcrt, re

def read_bytes(timeout=1.0):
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

# Wait for boot
time.sleep(8)
read_bytes(1.0)

# Send "echo hello world from ANKH kernel" and dump EVERYTHING
cmd = "echo hello world from ANKH kernel\r"
proc.stdin.write(cmd.encode())
proc.stdin.flush()
time.sleep(3)
raw = read_bytes(2.0)
print("RAW after 'echo hello world from ANKH kernel':")
print(repr(raw[:500]))
print("---")
print(clean(raw))

proc.terminate()