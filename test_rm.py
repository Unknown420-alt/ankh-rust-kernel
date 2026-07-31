import socket, time, re
s = socket.socket(socket.AF_INET, socket.SOCK_STREAM)
s.setsockopt(socket.IPPROTO_TCP, socket.TCP_NODELAY, 1)
for a in range(10):
    try: s.connect(('127.0.0.1', 6010)); break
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

# Create, verify, delete, verify gone
send("touch deltest.txt")
send("echo data > deltest.txt")
out = send("cat deltest.txt")
ck("cat before rm", out, "data")
out = send("ls")
ck("ls before rm", out, "deltest.txt")
send("rm deltest.txt")
out = send("cat deltest.txt")
ck("cat after rm (should fail)", out, "No such file")
out = send("ls")
# deltest.txt should NOT appear in ls output
has_it = "deltest.txt" in out.split('$')[0]
if not has_it:
    p+=1; print("  OK   ls after rm: file gone")
else:
    f+=1; print("  FAIL ls after rm: file still there")

# rm nonexistent
out = send("rm ghost.txt")
ck("rm nonexistent", out, "No such file")

# rm directory
send("mkdir delme")
send("rm delme")
out = send("ls")
has_delme = "delme" in out.split('$')[0]
if not has_delme:
    p+=1; print("  OK   rmdir works")
else:
    f+=1; print("  FAIL rmdir: dir still there")

# Everything else still works
ck("echo", send("echo hello"), "hello")
s.close()
print(f"\n=== RESULT: {p}/{p+f} PASS ===")