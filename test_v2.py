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

def drain(timeout=1.0):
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
drain(1.0)

def send(cmd):
    drain(0.1)
    proc.stdin.write((cmd + '\r').encode())
    proc.stdin.flush()
    time.sleep(3.0)
    return clean(drain(2.0))

print("=== INTERACTIVE TESTS ===")
print("\n>>> echo hello world")
r = send("echo hello world")
print(r)

print("\n>>> touch note.txt")
r = send("touch note.txt")
print(r)

print("\n>>> echo ANKH > note.txt")
r = send("echo ANKH kernel works > note.txt")
print(r)

print("\n>>> cat note.txt")
r = send("cat note.txt")
print(r)

print("\n>>> ls")
r = send("ls")
print(r)

print("\n>>> mkdir mydir")
r = send("mkdir mydir")
print(r)

print("\n>>> help")
r = send("help")
print(r)

proc.terminate()
print("\nDone.")