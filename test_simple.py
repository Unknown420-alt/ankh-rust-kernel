import subprocess, time, re, ctypes, sys
from ctypes import wintypes

proc = subprocess.Popen(
    [r"C:\Program Files\QEMU\qemu-system-x86_64.exe",
     "-kernel", r"D:\kerneltest1\ankh.bin",
     "-m", "128", "-nographic", "-no-reboot", "-display", "none",
     "-accel", "tcg", "-serial", "stdio", "-monitor", "none"],
    stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=subprocess.PIPE, bufsize=0
)

import msvcrt
kernel32 = ctypes.windll.kernel32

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

# Wait for full boot + demo
time.sleep(10)
boot = drain(1.0)
print("BOOT OK, bytes:", len(boot))

# Now send ONE command and wait 5 seconds for output
proc.stdin.write(b'echo hello\r')
proc.stdin.flush()
time.sleep(5)
resp = drain(2.0)
print("Response bytes:", len(resp))
if resp:
    text = resp.decode('utf-8', errors='replace')
    text = re.sub(r'\x1b\[[0-9;]*[a-zA-Z?\[]', '', text)
    print("Response:", text)
else:
    print("No response from serial")
    # Check if process is still alive
    poll = proc.poll()
    print("Process alive:", poll is None)

proc.terminate()