import socket, time, re

s = socket.socket(socket.AF_INET, socket.SOCK_STREAM)
s.setsockopt(socket.IPPROTO_TCP, socket.TCP_NODELAY, 1)
for attempt in range(10):
    try: s.connect(('127.0.0.1', 5615)); break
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

# Just wait for ARP packets and dump raw
for i in range(10):
    time.sleep(1)
    r = clean(drain(1.5))
    for line in r.split('\n'):
        l = line.strip()
        if 'RAW' in l or 'ARP' in l:
            print(l[:200])

s.close()