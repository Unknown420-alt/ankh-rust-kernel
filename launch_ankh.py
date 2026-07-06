"""Test keyboard input via QMP sendkey with dual UART+keyboard poll."""
import subprocess, time, socket, re, os

for p in subprocess.run(["taskkill", "/F", "/IM", "qemu-system-x86_64.exe"], capture_output=True).stdout: pass
time.sleep(1)

LOG = r"D:\kerneltest1\serial.log"
if os.path.exists(LOG): os.remove(LOG)

proc = subprocess.Popen(
    [r"C:\Program Files\qemu\qemu-system-x86_64.exe",
     "-cdrom", r"D:\kerneltest1\ankh_boot3.iso",
     "-m", "128", "-nographic",
     "-serial", f"file:{LOG}",
     "-display", "none", "-no-reboot", "-no-shutdown",
     "-qmp", "tcp:127.0.0.1:5593,server=on,wait=off"],
    stdin=subprocess.DEVNULL, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)

qmp = None
for _ in range(20):
    time.sleep(1)
    try:
        qmp = socket.socket(socket.AF_INET, socket.SOCK_STREAM)
        qmp.settimeout(3)
        qmp.connect(('127.0.0.1', 5593))
        break
    except: qmp = None
if not qmp: print("QMP fail"); proc.terminate(); exit(1)

qmp.sendall(b'{"execute":"qmp_capabilities"}')
time.sleep(0.5)
try: qmp.recv(4096)
except: pass

def sendkey(key):
    msg = f'{{"execute":"sendkey","arguments":{{"key":"{key}","hold_ms":10}}}}'
    qmp.sendall(msg.encode())
    time.sleep(0.8)

print("Booting ANKH kernel...")
time.sleep(30)

# Read boot
boot = open(LOG, 'rb').read().decode('utf-8', errors='replace')
boot = re.sub(r'\x1b\[[0-9;]*[A-Za-z]', '', boot)
boot = re.sub(r'\x1b\[[0-9;]*[Hm]', '', boot)
boot = re.sub(r'\x1b\[\?25[hl]', '', boot)
boot = re.sub(r'\x1b\[2J', '', boot)
idx = boot.find("Running!")
if idx >= 0:
    for l in boot[idx:].split('\n')[:3]:
        if l.strip(): print(l)

print("\n=== ANKH Shell (keyboard input via QMP sendkey) ===\n")

KEY_MAP = {
    'a':'a','b':'b','c':'c','d':'d','e':'e','f':'f','g':'g','h':'h',
    'i':'i','j':'j','k':'k','l':'l','m':'m','n':'n','o':'o','p':'p',
    'q':'q','r':'r','s':'s','t':'t','u':'u','v':'v','w':'w','x':'x',
    'y':'y','z':'z',' ':'space',
}

prev = os.path.getsize(LOG)
commands = ["help", "version", "ls"]

for cmd in commands:
    print(f"> {cmd}")
    for ch in cmd:
        if ch in KEY_MAP:
            sendkey(KEY_MAP[ch])
    sendkey("ret")
    time.sleep(4)

    cur = open(LOG, 'rb').read()
    text = cur[prev:].decode('utf-8', errors='replace')
    text = re.sub(r'\x1b\[[0-9;]*[A-Za-z]', '', text)
    text = re.sub(r'\x1b\[[0-9;]*[Hm]', '', text)
    text = re.sub(r'\x1b\[\?25[hl]', '', text)
    text = re.sub(r'\x1b\[2J', '', text)
    lines = [l.strip() for l in text.split('\n') if l.strip() and l.strip() != '/ $']
    prev = len(cur)
    for l in lines:
        print(f"  {l}")
    if not lines:
        print("  [no output]")

qmp.close()
proc.terminate()
proc.wait(timeout=5)
print("\nDone.")
