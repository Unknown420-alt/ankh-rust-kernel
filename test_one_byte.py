import subprocess, time, socket, os

LOG = r"D:\kerneltest1\serial.log"
for p in subprocess.run(["taskkill", "/F", "/IM", "qemu-system-x86_64.exe"], capture_output=True).stdout: pass
time.sleep(1)
if os.path.exists(LOG): os.remove(LOG)

proc = subprocess.Popen(
    [r"C:\Program Files\qemu\qemu-system-x86_64.exe",
     "-cdrom", r"D:\kerneltest1\ankh_boot3.iso",
     "-m", "128", "-nographic", "-serial", f"file:{LOG}",
     "-display", "none", "-no-reboot", "-no-shutdown",
     "-qmp", "tcp:127.0.0.1:5585,server=on,wait=off"],
    stdin=subprocess.DEVNULL, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)

qmp = None
for _ in range(20):
    time.sleep(1)
    try:
        qmp = socket.socket(socket.AF_INET, socket.SOCK_STREAM)
        qmp.settimeout(3)
        qmp.connect(('127.0.0.1', 5585))
        break
    except: qmp = None
if not qmp:
    print("FAIL"); proc.terminate(); exit(1)

qmp.sendall(b'{"execute":"qmp_capabilities"}')
time.sleep(0.5)
try: qmp.recv(4096)
except: pass

def hmp(cmd):
    msg = f'{{"execute":"human-monitor-command","arguments":{{"command-line":"{cmd}"}}}}'
    qmp.sendall(msg.encode())
    time.sleep(0.3)
    try: qmp.recv(4096)
    except: pass

print("Boot wait...")
time.sleep(28)
before = os.path.getsize(LOG)

# Send "help" via loopback — do NOT read RBR via QMP
hmp("o /b 0x3FC 0x1C")  # loopback on
for ch in "help":
    hmp(f"o /b 0x3F8 0x{ord(ch):02X}")
    time.sleep(0.05)
hmp("o /b 0x3F8 0x0D")  # Enter
time.sleep(0.1)
hmp("o /b 0x3FC 0x0B")  # loopback off
time.sleep(5)

after = os.path.getsize(LOG)
diff = after - before
print(f"Log grew by {diff} bytes")
if diff > 0:
    with open(LOG, 'rb') as f:
        data = f.read()
    text = ''.join(chr(b) if 32 <= b < 127 else '.' for b in data[before:after])
    print(text[:2000])

qmp.close()
proc.terminate()
proc.wait(timeout=5)
