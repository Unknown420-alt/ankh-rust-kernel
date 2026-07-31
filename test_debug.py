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

# Wait for boot + demo
time.sleep(10)
boot = drain(1.0)
text = boot.decode('utf-8', errors='replace')
text = re.sub(r'\x1b\[[0-9;]*[a-zA-Z?\[]', '', text)

# Check if shell loop started
if '[SHELL] Interactive loop started' in text:
    print("Shell loop IS running!")
else:
    print("Shell loop NOT started yet")
    # Show last 10 lines of boot
    lines = text.strip().split('\n')
    for l in lines[-10:]:
        print(f"  {l.strip()}")

# Send a command
proc.stdin.write(b'echo hello\r')
proc.stdin.flush()

# Read for 5 seconds
time.sleep(5)
resp = drain(2.0)
text2 = resp.decode('utf-8', errors='replace')
text2 = re.sub(r'\x1b\[[0-9;]*[a-zA-Z?\[]', '', text2)
if text2.strip():
    print("\n=== RESPONSE ===")
    print(text2)
else:
    print("\nNo response after echo command")

proc.terminate()