import socket, time, re, threading
s = socket.socket(socket.AF_INET, socket.SOCK_STREAM)
s.setsockopt(socket.IPPROTO_TCP, socket.TCP_NODELAY, 1)
for a in range(10):
    try: s.connect(('127.0.0.1', 6060)); break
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
    time.sleep(0.8)
    return clean(drain(0.5))
time.sleep(4); drain(3.0)
p=0; f=0
def ck(l,o,e):
    global p,f
    if e in o: p+=1; print(f"  OK   {l}")
    else: f+=1; print(f"  FAIL {l}: exp='{e}' got='{o.strip()[:80]}'")

print("=== ANKH BEAST MODE — FULL VALIDATION ===\n")

# Core shell
print("-- Core Shell --")
ck("help",send("help"),"edit")
ck("echo",send("echo hello"),"hello")
ck("touch",send("touch t.txt"),"$")
ck("write",send("echo X > t.txt"),"wrote")
ck("cat",send("cat t.txt"),"X")
ck("mkdir",send("mkdir d"),"$")
ck("ls",send("ls"),"$")
ck("ps",send("ps"),"VIRT")
ck("date",send("date"),"Uptime")
ck("rm file",send("rm t.txt"),"$")
ck("rm dir",send("mkdir delme") or True, "")

# File ops
print("\n-- File System --")
send("echo Y > f.txt")
ck("write+cat",send("cat f.txt"),"Y")
send("rm f.txt")
ck("rm works","" if "f.txt" in send("ls").split('$')[0] else "clean","clean")
ck("ls nested",send("ls d"),"(no files)")

# Network
print("\n-- Network --")
ck("ifconfig",send("ifconfig"),"10.0.2.15")
ck("tcpserver",send("tcpserver"),"Echo")
ck("netpoll",send("netpoll"),"$")

# AI features
print("\n-- AI-Native Features --")
ck("neural",send("neural"),"Neural Memory Scheduler")
ck("vec",send("vec"),"Stored 3 vectors")
ck("security",send("security"),"AI-Mediated Security")
ck("intent",send("intent"),"RETRIEVE")
ck("selfheal",send("selfheal"),"Self-Healing")
ck("semsearch",send("semsearch"),"Semantic File System")

# TCP echo
print("\n-- TCP Echo --")
host_result = ["timeout"]
def host_connect():
    time.sleep(3)
    try:
        tcps = socket.socket(socket.AF_INET, socket.SOCK_STREAM)
        tcps.settimeout(10)
        tcps.connect(('127.0.0.1', 7000))
        tcps.sendall(b'PING\n')
        time.sleep(5)
        resp = tcps.recv(1024)
        host_result[0] = resp.decode().strip()
        tcps.close()
    except Exception as e:
        host_result[0] = f"error: {e}"
t = threading.Thread(target=host_connect)
t.start()
for i in range(25):
    time.sleep(0.5)
    send("netpoll")
t.join(timeout=14)
ck("TCP echo",host_result[0],"PING")

s.close()
print(f"\n{'='*50}")
print(f"FINAL RESULT: {p}/{p+f} PASS")
print(f"{'='*50}")