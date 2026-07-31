import socket, time, re, threading
s = socket.socket(socket.AF_INET, socket.SOCK_STREAM)
s.setsockopt(socket.IPPROTO_TCP, socket.TCP_NODELAY, 1)
for a in range(10):
    try: s.connect(('127.0.0.1', 6065)); break
    except: time.sleep(1)
else:
    print("FAIL"); exit(1)
s.settimeout(0.5)
def drain(t=2.0):
    d = b""; st = time.time()
    while time.time()-st<t:
        try:
            c=s.recv(4096)
            if c: d+=c
        except: time.sleep(0.01)
    return d
def clean(b):
    return re.sub(r'\x1b\[[0-9;]*[a-zA-Z?\[]','',b.decode('utf-8',errors='ignore'))
def send(cmd):
    s.sendall((cmd+'\r').encode())
    time.sleep(1.2)
    return clean(drain(0.8))
time.sleep(5); drain(4.0)
p=0; f=0
def ck(l,o,e):
    global p,f
    if "EXC:UD" in o:
        f+=1; print(f"  FAIL {l}: EXC:UD crash")
        return False
    if e in o: p+=1; print(f"  OK   {l}"); return True
    else: f+=1; print(f"  FAIL {l}: exp='{e}' got='{o.strip()[:80]}'"); return False

# Test each AI feature from fresh boot
ck("security",send("security"),"AI-Mediated")
ck("intent",send("intent"),"RETRIEVE")
ck("selfheal",send("selfheal"),"Self-Healing")
ck("semsearch",send("semsearch"),"Semantic File System")
ck("neural",send("neural"),"Neural Memory")
ck("vec",send("vec"),"Stored 3 vectors")
s.close()
print(f"\n=== RESULT: {p}/{p+f} PASS ===")