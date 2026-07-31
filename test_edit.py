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

def drain(timeout=0.3):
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

def send(cmd):
    """Send a command to the shell and collect output"""
    drain(0.1)
    for ch in cmd:
        proc.stdin.write(ch.encode())
        proc.stdin.flush()
        time.sleep(0.015)
    proc.stdin.write(b'\r')
    proc.stdin.flush()
    time.sleep(1.5)
    return clean(drain(0.5))

# Wait for boot + demo
time.sleep(10)
boot = clean(drain(1.0))
print("=" * 60)
print("BOOT OK")
print("=" * 60)

print("\n--- Edit a new file ---")
r = send("edit note.txt")
print(r)

print("--- Type 3 lines ---")
r = send("This is line 1 of my note")
print(r)
r = send("Line 2 says hello from ANKH")
print(r)
r = send("Line 3 is the last line")
print(r)

print("--- Save and quit ---")
r = send(":wq")
print(r)

print("--- Cat the file ---")
r = send("cat note.txt")
print(r)

print("--- ls ---")
r = send("ls")
print(r)

print("--- Edit existing file ---")
r = send("edit note.txt")
print(r)

print("--- Add more lines ---")
r = send("Line 4 added by editor")
print(r)
r = send(":wq")
print(r)

print("--- Cat updated file ---")
r = send("cat note.txt")
print(r)

proc.terminate()
print("\nDone.")