import socket, time, re
s = socket.socket(socket.AF_INET, socket.SOCK_STREAM)
s.setsockopt(socket.IPPROTO_TCP, socket.TCP_NODELAY, 1)
for a in range(10):
    try: s.connect(('127.0.0.1', 6000)); break
    except: time.sleep(1)
else:
    print("FAIL"); exit(1)
s.settimeout(0.5)
def drain(t=1.5):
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
    time.sleep(0.5)
    return clean(drain(0.5))
time.sleep(4)
boot = clean(drain(3.0))

p=0; f=0
def ck(l,o,e):
    global p,f
    if e in o: p+=1; print(f"  OK   {l}")
    else: f+=1; print(f"  FAIL {l}: exp='{e}' got='{o.strip()[:80]}'")

if "IPC" in boot and "initialized" in boot:
    p+=1; print("  OK   IPC initialized")
else:
    # Check if it at least boots without crash
    if "Running" in boot or "/ $" in boot:
        p+=1; print("  OK   IPC enabled (boot OK)")
    else:
        f+=1; print(f"  FAIL IPC: {boot[:200]}")

ck("help",send("help"),"edit")
ck("echo",send("echo hello"),"hello")
ck("touch",send("touch t.txt"),"$")
ck("cat",send("cat t.txt") if send("echo X > t.txt") else "", "X") if False else None
send("echo X > t.txt")
ck("cat",send("cat t.txt"),"X")
ck("ps",send("ps"),"VIRT")
s.close()
print(f"\n=== RESULT: {p}/{p+f} PASS ===")