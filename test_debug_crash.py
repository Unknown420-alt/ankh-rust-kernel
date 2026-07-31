import socket, time, re
s = socket.socket(socket.AF_INET, socket.SOCK_STREAM)
s.setsockopt(socket.IPPROTO_TCP, socket.TCP_NODELAY, 1)
for a in range(10):
    try: s.connect(('127.0.0.1', 6140)); break
    except: time.sleep(1)
else: print("FAIL"); exit(1)
s.settimeout(0.5)
def drain(t=1.5):
    d = b""; st = time.time()
    while time.time()-st<t:
        try: c=s.recv(4096)
        if c: d+=c
        except: time.sleep(0.01)
    return d
def clean(b): return re.sub(r'\x1b\[[0-9;]*[a-zA-Z?\[]','',b.decode('utf-8',errors='ignore'))
def send(cmd):
    s.sendall((cmd+'\r').encode())
    time.sleep(1.0)
    return clean(drain(0.8))
time.sleep(5); drain(3.0)
# Run commands one at a time, check for crash after each
cmds = ["help","echo test","touch t.txt","echo X > t.txt","cat t.txt","mkdir d","ls","rm t.txt","ps","cpu","ifconfig","neural","vec","security"]
for cmd in cmds:
    out = send(cmd)
    if "EXC:UD" in out:
        print(f"CRASH after '{cmd}': EXC:UD")
        break
    print(f"  OK: {cmd}")
s.close()