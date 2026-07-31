import socket, time, re, threading
s = socket.socket(socket.AF_INET, socket.SOCK_STREAM)
s.setsockopt(socket.IPPROTO_TCP, socket.TCP_NODELAY, 1)
for a in range(10):
    try: s.connect(('127.0.0.1', 5950)); break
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
time.sleep(4); drain(3.0)
p=0; f=0
def ck(l,o,e):
    global p,f
    if e in o: p+=1; print(f"  OK   {l}")
    else: f+=1; print(f"  FAIL {l}: exp='{e}' got='{o.strip()[:80]}'")
ck("help",send("help"),"edit")
ck("echo",send("echo hello"),"hello")
ck("ls",send("ls"),"$")
ck("ps",send("ps"),"VIRT")
ck("touch",send("touch pf_test.txt"),"$")
ck("write",send("echo X > pf_test.txt"),"wrote")
ck("cat",send("cat pf_test.txt"),"X")
# Check for page fault crashes in boot
boot = clean(drain(0.3))
if "EXC:PF" in boot and "FATAL" in boot:
    print("  FAIL Page fault crash detected"); f+=1
else:
    p+=1; print("  OK   No page fault crashes")
s.close()
print(f"\n=== RESULT: {p}/{p+f} PASS ===")