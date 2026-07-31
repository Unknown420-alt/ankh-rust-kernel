import socket, time, re
s = socket.socket(socket.AF_INET, socket.SOCK_STREAM)
s.setsockopt(socket.IPPROTO_TCP, socket.TCP_NODELAY, 1)
for a in range(10):
    try: s.connect(('127.0.0.1', 5920)); break
    except: time.sleep(1)
else:
    print("FAIL"); exit(1)
s.settimeout(0.5)
def drain(t=2.0):
    d = b""; st = time.time()
    while time.time() - st < t:
        try:
            c = s.recv(4096)
            if c: d += c
        except: time.sleep(0.01)
    return d
def clean(b):
    return re.sub(r'\x1b\[[0-9;]*[a-zA-Z?\[]', '', b.decode('utf-8', errors='ignore'))
def send(cmd):
    s.sendall((cmd + '\r').encode())
    time.sleep(0.5)
    return clean(drain(0.5))

time.sleep(4)
boot = clean(drain(3.0))
# Check if prompt shows CWD
print("=== BOOT PROMPT CHECK ===")
if "/" in boot and "$" in boot:
    print("OK: Prompt shows CWD with path and $")
else:
    print(f"FAIL: Prompt output: {repr(boot[:200])}")

# Check prompt after command
out = send("pwd")
print(f"pwd: {out.strip()}")

# Verify prompt shows path
out2 = send("help")
prompt_line = [l for l in out2.split('\n') if '$' in l]
if prompt_line:
    print(f"Prompt line: {prompt_line[0].strip()}")
else:
    print(f"Output: {out2.strip()[:100]}")

s.close()