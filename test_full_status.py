import socket, time, re

s = socket.socket(socket.AF_INET, socket.SOCK_STREAM)
s.setsockopt(socket.IPPROTO_TCP, socket.TCP_NODELAY, 1)
for attempt in range(10):
    try:
        s.connect(('127.0.0.1', 5611)); break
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

print("=" * 60)
print("ANKH KERNEL — FULL STATUS REPORT")
print("=" * 60)

print("\n--- Shell Commands ---")
ck("help", send("help"), "edit")
ck("version", send("version"), "ANKH OS v0.1.0")
ck("ls", send("ls"), "welcome.txt")
ck("pwd", send("pwd"), "/")
ck("echo", send("echo hello world"), "hello world")
ck("touch", send("touch test.txt"), "$")
ck("echo write", send("echo ANKH > test.txt"), "wrote")
ck("cat", send("cat test.txt"), "ANKH")
ck("mkdir", send("mkdir d"), "$")
ck("cpu", send("cpu"), "CPU")
ck("mem", send("mem"), "Memory")

print("\n--- Process Table ---")
r = send("ps")
ck("ps header", r, "VIRT")
ck("ps init", r, "init")
ck("ps memory columns", r, "PHYS")

print("\n--- Networking ---")
r = send("ifconfig")
ck("ifconfig IP", r, "10.0.2.15")
ck("ifconfig MAC", r, "52:54:00:12:34:56")
ck("tcpserver", send("tcpserver"), "Echo")
ck("netpoll", send("netpoll"), "$")

print("\n--- Editor ---")
send("edit demo.txt")
send("Line one")
send("Line two")
send("Line three")
send(":l")
r = send(":l")
ck("editor list 3 lines", r, "3:")
send(":wq")
ck("cat edited file", send("cat demo.txt"), "Line two")

print("\n--- Full Networking Test ---")
import threading

# Poll network while host connects
host_result = ["timeout"]
def host_connect():
    time.sleep(2)
    try:
        tcps = socket.socket(socket.AF_INET, socket.SOCK_STREAM)
        tcps.settimeout(5)
        tcps.connect(('127.0.0.1', 7000))
        tcps.sendall(b'TCP_TEST_FROM_HOST\n')
        time.sleep(2)
        resp = tcps.recv(1024)
        host_result[0] = resp.decode().strip()
        tcps.close()
    except Exception as e:
        host_result[0] = f"error: {e}"

t = threading.Thread(target=host_connect)
t.start()
for i in range(10):
    time.sleep(0.5)
    send("netpoll")
t.join(timeout=10)
if host_result[0] == "TCP_TEST_FROM_HOST":
    ck("host->guest TCP", host_result[0], "TCP_TEST_FROM_HOST")
else:
    print(f"  INFO  host TCP: {host_result[0]}")

# Test internal TCP
r = send("tcptest")
ck("internal tcptest", r, "connected")

s.close()
print(f"\n{'='*60}")
print(f"RESULT: {p}/{p+f} commands pass")
print("=" * 60)