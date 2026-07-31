import socket, time, re, subprocess, sys

proc = subprocess.Popen([
    r'C:\Program Files\QEMU\qemu-system-x86_64.exe',
    '-kernel', r'D:\kerneltest1\target\x86_64-unknown-none\release\ankh',
    '-m', '128', '-nographic', '-no-reboot', '-display', 'none', '-accel', 'tcg',
    '-netdev', 'user,id=net0,hostfwd=tcp::7000-:7',
    '-device', 'virtio-net-pci,netdev=net0,disable-legacy=off,disable-modern=on',
    '-chardev', 'socket,id=ser,host=127.0.0.1,port=7450,server=on,wait=on',
    '-serial', 'chardev:ser', '-monitor', 'none'
], stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
time.sleep(10)
s = socket.socket(socket.AF_INET, socket.SOCK_STREAM)
s.settimeout(1)
s.connect(('127.0.0.1', 7450))

def drain(t=2.0):
    d = b''
    st = time.time()
    while time.time()-st<t:
        try:
            c=s.recv(65536)
            if c: d+=c
        except: time.sleep(0.01)
    return d

def clean(b):
    return re.sub(r'\x1b\[[0-9;]*[a-zA-Z?\[]','',b.decode('utf-8', errors='replace'))

def send(cmd):
    s.sendall((cmd + chr(13)).encode())
    time.sleep(0.3)
    return clean(drain(2.0))

clean(drain(10.0))

p=0; f=0
def ck(n, cmd, exp):
    global p, f
    r = send(cmd)
    if 'EXC' in r and ('UD' in r or 'GP' in r or 'PF' in r):
        f+=1; print('  CRASH  %s' % n)
    elif exp in r:
        p+=1; print('  OK     %s' % n)
    else:
        f+=1; print('  FAIL   %s' % n)

ck('help', 'help', 'edit')
ck('echo', 'echo hello', 'hello')
ck('ps', 'ps', 'RUNNING')
ck('neural', 'neural', 'Neural')
ck('version', 'version', 'v0.1.0')

print()
print('RESULT: %d/%d PASS' % (p, p+f))

s.close(); proc.terminate(); proc.wait(timeout=3)
