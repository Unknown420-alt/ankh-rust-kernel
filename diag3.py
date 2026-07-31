import socket, time, subprocess, sys

proc = subprocess.Popen([
    r'C:\Program Files\QEMU\qemu-system-x86_64.exe',
    '-kernel', r'D:\kerneltest1\target\x86_64-unknown-none\release\ankh',
    '-m', '128', '-nographic', '-no-reboot', '-display', 'none', '-accel', 'tcg',
    '-chardev', 'socket,id=ser,host=127.0.0.1,port=7806,server=on,wait=on',
    '-serial', 'chardev:ser', '-monitor', 'none'
], stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)

print("Waiting 15s for boot...")
time.sleep(15)

try:
    s = socket.socket(socket.AF_INET, socket.SOCK_STREAM)
    s.settimeout(3)
    s.connect(('127.0.0.1', 7806))
    d = b''
    try:
        while True:
            c = s.recv(65536)
            if c: d += c
            else: break
    except: pass
    s.close()
    t = d.decode('utf-8', errors='replace')
    for line in t.split('\n'):
        line = line.strip()
        if line:
            print(line)
except Exception as e:
    print(f"Connection error: {e}")

proc.terminate()
try: proc.wait(timeout=3)
except: proc.kill()
