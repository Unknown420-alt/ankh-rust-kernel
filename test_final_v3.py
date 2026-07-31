import socket, time, re
s = socket.socket(socket.AF_INET, socket.SOCK_STREAM)
s.setsockopt(socket.IPPROTO_TCP, socket.TCP_NODELAY, 1)
for a in range(10):
    try: s.connect(('127.0.0.1', 5700)); break
    except: time.sleep(1)
else: print("FAIL: cannot connect"); exit(1)
s.settimeout(0.5)
def drain(t=1.5):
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
def send(cmd):
    s.sendall((cmd+'\r').encode())
    time.sleep(0.8)
    return clean(drain(0.5))

p=0; f=0
def ck(l,o,e):
    global p,f
    if e in o: p+=1; print(f"  OK  {l}")
    else: f+=1; print(f"  FAIL {l}: got '{o[:80]}'")

print("=== FINAL VALIDATION ===\n")
ck("help", send("help"), "edit")
ck("echo", send("echo hello"), "hello")
ck("touch", send("touch t.txt"), "$")
ck("write", send("echo X > t.txt"), "wrote")
ck("cat", send("cat t.txt"), "X")
ck("mkdir", send("mkdir d"), "$")
ck("ps VIRT", send("ps"), "VIRT")
ck("ifconfig", send("ifconfig"), "10.0.2.15")
ck("tcpserver", send("tcpserver"), "Echo")
ck("netpoll", send("netpoll"), "$")

s.close()
print(f"\nResult: {p}/{p+f} PASS")