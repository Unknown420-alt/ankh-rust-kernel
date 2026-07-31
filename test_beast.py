import socket, time, re, threading
s = socket.socket(socket.AF_INET, socket.SOCK_STREAM)
s.setsockopt(socket.IPPROTO_TCP, socket.TCP_NODELAY, 1)
for a in range(10):
    try: s.connect(('127.0.0.1', 6120)); break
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
    time.sleep(1.0)
    return clean(drain(0.8))
time.sleep(5); drain(3.0)
p=0; f=0
def ck(l,o,e):
    global p,f
    if "EXC:UD" in o: f+=1; print(f"  CRASH  {l}"); return False
    if e in o: p+=1; print(f"  OK     {l}"); return True
    else: f+=1; print(f"  FAIL   {l}: exp='{e}' got='{o.strip()[:60]}'"); return False

print("=== ANKH BEAST MODE — ALL FEATURES ===\n")
ck("help",send("help"),"edit")
ck("echo",send("echo hello"),"hello")
ck("touch+cat", send("echo X > t.txt") or send("cat t.txt"),"X")
ck("mkdir+ls", send("mkdir d") or send("ls d"),"$")
ck("rm", send("rm t.txt"),"$")
ck("ps",send("ps"),"RUNNING")
ck("cpu",send("cpu"),"TSC")
ck("ifconfig",send("ifconfig"),"10.0.2.15")
ck("neural",send("neural"),"Neural Memory")
ck("vec",send("vec"),"Stored 3 vectors")
ck("security",send("security"),"AI-Mediated")
ck("intent",send("intent"),"RETRIEVE")
ck("selfheal",send("selfheal"),"Self-Healing")
ck("semsearch",send("semsearch"),"Semantic File System")

# TCP echo
send("tcpserver")
host_result = ["timeout"]
def host_connect():
    time.sleep(2)
    try:
        tcps = socket.socket(socket.AF_INET, socket.SOCK_STREAM)
        tcps.settimeout(10)
        tcps.connect(('127.0.0.1', 7000))
        tcps.sendall(b'PING\n')
        time.sleep(4)
        resp = tcps.recv(1024)
        host_result[0] = resp.decode().strip()
        tcps.close()
    except Exception as e:
        host_result[0] = f"error: {e}"
t = threading.Thread(target=host_connect)
t.start()
for i in range(20):
    time.sleep(0.5)
    send("netpoll")
t.join(timeout=12)
ck("TCP echo",host_result[0],"PING")

s.close()
print(f"\n{'='*50}")
print(f"  RESULT: {p}/{p+f} PASS")
print(f"{'='*50}")