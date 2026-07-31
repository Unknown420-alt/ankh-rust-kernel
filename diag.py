import socket, time, subprocess

proc = subprocess.Popen([
    r'C:\Program Files\QEMU\qemu-system-x86_64.exe',
    '-kernel', r'D:\kerneltest1\target\x86_64-unknown-none\release\ankh',
    '-m', '128', '-nographic', '-no-reboot', '-display', 'none', '-accel', 'tcg',
    '-chardev', 'socket,id=ser,host=127.0.0.1,port=7601,server=on,wait=on',
    '-serial', 'chardev:ser', '-monitor', 'none'
], stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)

time.sleep(12)
try:
    s = socket.socket()
    s.settimeout(2)
    s.connect(('127.0.0.1', 7601))
    d = b''
    try:
        while True: c = s.recv(65536); d += c if c else b''
    except: pass
    s.close()
    t = d.decode('utf-8', errors='replace')
    for l in t.split('\n'):
        l = l.strip()
        if l: print(l)
except Exception as e:
    print(f"Error: {e}")

proc.terminate()
try: proc.wait(timeout=3)
except: proc.kill()
