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

def drain(timeout=0.5):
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

# Wait for boot + demo
time.sleep(8)
boot = clean(drain(1.0))
print("BOOT OK")

def send(cmd, wait=2.0):
    drain(0.1)
    for ch in cmd:
        proc.stdin.write(ch.encode())
        proc.stdin.flush()
        time.sleep(0.02)
    proc.stdin.write(b'\r')
    proc.stdin.flush()
    time.sleep(wait)
    return clean(drain(0.5))

print("\n--- echo hello ---")
print(send("echo hello world from ANKH"))

print("\n--- mkdir ---")
print(send("mkdir mydir"))

print("\n--- touch ---")
print(send("touch note.txt"))

print("\n--- write to file ---")
print(send("echo ANKH kernel works > note.txt"))

print("\n--- cat note.txt ---")
print(send("cat note.txt"))

print("\n--- ls ---")
print(send("ls"))

print("\n--- help ---")
print(send("help"))

proc.terminate()
print("\nDone.")