#!/usr/bin/env python3
import socket, time, subprocess, os, json

QEMU = r"C:\Program Files\qemu\qemu-system-x86_64.exe"
ISO = r"E:\vmtest\kerneltest1\ankh_gp_fix.iso"
QMP_PORT = 4460
SS = r"E:\vmtest\kerneltest1\ss"
os.makedirs(SS, exist_ok=True)

proc = subprocess.Popen([
    QEMU, "-cdrom", ISO, "-m", "128", "-display", "sdl",
    "-qmp", f"tcp:127.0.0.1:{QMP_PORT},server,nowait",
])
print(f"QEMU PID {proc.pid}")
time.sleep(4)

sock = socket.socket(socket.AF_INET, socket.SOCK_STREAM)
sock.settimeout(5)
for i in range(5):
    try:
        sock.connect(("127.0.0.1", QMP_PORT))
        sock.recv(4096)
        sock.sendall(b'{"execute":"qmp_capabilities"}\n')
        sock.recv(4096)
        print("QMP OK"); break
    except:
        time.sleep(1)
else:
    print("QMP FAIL"); proc.terminate(); exit(1)

def key(k):
    cmd = (json.dumps({"execute":"sendkey","arguments":{"key":k,"hold-time":50}}) + "\n").encode()
    sock.sendall(cmd)
    time.sleep(0.12)

def snap(name):
    cmd = (json.dumps({"execute":"screendump","arguments":{"filename":f"{SS}/{name}.ppm"}}) + "\n").encode()
    sock.sendall(cmd)
    time.sleep(0.5)

print("Boot wait 15s...")
time.sleep(15)
snap("01_boot")

for cmd_name, cmd_text in [("help","help"), ("uptime","uptime"), ("version","version"), ("ps","ps"), ("mem","mem"), ("ls","ls"), ("ai","ai")]:
    print(f"-> {cmd_name}")
    for c in cmd_text: key(c)
    key("ret")
    time.sleep(2)
    snap(f"02_{cmd_name}")

sock.close()
proc.terminate()
proc.wait(5)
print("DONE - check ss/ folder for PPM screenshots")
