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

def read_all(timeout=0.5):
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
            time.sleep(0.02)
    return result

def clean(text):
    text = text.decode('utf-8', errors='replace')
    text = re.sub(r'\x1b\[[0-9;]*[a-zA-Z?\[]', '', text)
    return text

# Wait for full boot
time.sleep(6)
boot = clean(read_all(1.0))
print("=" * 60)
print("ANKH KERNEL BOOT")
print("=" * 60)
for line in boot.split('\n'):
    line = line.strip()
    if line:
        print(f"  {line}")

def send_cmd(cmd, wait=2.0):
    # Send each character individually to avoid serial buffer overflow
    for ch in cmd:
        proc.stdin.write(ch.encode())
        proc.stdin.flush()
        time.sleep(0.02)
    # Send carriage return to execute
    proc.stdin.write(b'\r')
    proc.stdin.flush()
    time.sleep(wait)
    resp = clean(read_all(1.5))
    return resp

print("\n" + "=" * 60)
print("LIVE SHELL COMMANDS")
print("=" * 60)

print("\n>>> echo hello world from ANKH kernel")
print(send_cmd("echo hello world from ANKH kernel"))

print("\n>>> mkdir mydir")
print(send_cmd("mkdir mydir"))

print("\n>>> touch mydir/hello.txt")
print(send_cmd("touch mydir/hello.txt"))

print("\n>>> ls mydir")
print(send_cmd("ls mydir"))

print("\n>>> echo ANKH kernel works > mydir/hello.txt")
print(send_cmd("echo ANKH kernel works > mydir/hello.txt"))

print("\n>>> cat mydir/hello.txt")
print(send_cmd("cat mydir/hello.txt"))

print("\n>>> ls")
print(send_cmd("ls"))

print("\n>>> help")
print(send_cmd("help"))

print("\n>>> version")
print(send_cmd("version"))

proc.terminate()
print("\nDone.")