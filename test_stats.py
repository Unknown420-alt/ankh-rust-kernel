import socket, time, re

s = socket.socket(socket.AF_INET, socket.SOCK_STREAM)
s.setsockopt(socket.IPPROTO_TCP, socket.TCP_NODELAY, 1)
for attempt in range(10):
    try:
        s.connect(('127.0.0.1', 5610)); break
    except: time.sleep(1)
else:
    print("FAIL"); exit(1)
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

def send(cmd):
    s.sendall((cmd+'\r').encode())
    time.sleep(1.0)
    return clean(drain(0.8))

p=0; f=0
def ck(l,o,e):
    global p,f
    if e in o: p+=1; print(f"  OK  {l}")
    else: f+=1; print(f"  FAIL {l}")

print("=== ANKH KERNEL STATUS ===\n")
ck("help", send("help"), "help")
ck("version", send("version"), "ANKH OS v0.1.0")
ck("ls", send("ls"), "welcome.txt")
ck("pwd", send("pwd"), "/")
ck("echo", send("echo hello"), "hello")
ck("touch", send("touch t.txt"), "$")
ck("echo write", send("echo ANKH > t.txt"), "wrote")
ck("cat", send("cat t.txt"), "ANKH")
ck("mkdir", send("mkdir d"), "$")
ck("ls d", send("ls d"), "$")
ck("cpu", send("cpu"), "CPU")
ck("mem", send("mem"), "Memory")
ck("ps", send("ps"), "init")
ck("uptime", send("uptime"), "uptime")
ck("ifconfig", send("ifconfig"), "10.0.2.15")
ck("tcpserver", send("tcpserver"), "Echo")
ck("edit", send("edit x.txt"), "new file")
send("hello"); send(":wq")
ck("cat x.txt", send("cat x.txt"), "hello")
ck("netpoll", send("netpoll"), "$")
ck("kill", send("kill"), "kill")

s.close()
print(f"\n=== {p}/{p+f} PASS ===")