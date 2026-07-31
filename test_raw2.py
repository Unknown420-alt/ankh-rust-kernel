import socket, time, re, threading

s = socket.socket(socket.AF_INET, socket.SOCK_STREAM)
s.setsockopt(socket.IPPROTO_TCP, socket.TCP_NODELAY, 1)
for attempt in range(10):
    try: s.connect(('127.0.0.1', 5616)); break
    except: time.sleep(1)
else: print("FAIL"); exit(1)
s.settimeout(0.5)
def drain(t=2.0):
    d=b""; st=time.time()
    while time.time()-st<t:
        try:
            c=s.recv(4096)
            if c: d+=c
        except: time.sleep(0.01)
    return d
def clean(b):
    return re.sub(r'\x1b\[[0-9;]*[a-zA-Z?\[]','',b.decode('utf-8',errors='ignore'))
time.sleep(3); drain(2.0)

# Trigger host connection
def host_connect():
    time.sleep(2)
    try:
        tcps = socket.socket(socket.AF_INET, socket.SOCK_STREAM)
        tcps.settimeout(5)
        tcps.connect(('127.0.0.1', 7000))
        tcps.sendall(b'X\n')
        time.sleep(3)
        tcps.close()
    except: pass

t = threading.Thread(target=host_connect)
t.start()
for i in range(10):
    time.sleep(1)
    r = clean(drain(1.5))
    for line in r.split('\n'):
        l = line.strip()
        if 'RAW' in l:
            print(l[:250])
t.join(timeout=10)
s.close()