import socket, time, re

sock = socket.socket(socket.AF_INET, socket.SOCK_STREAM)
sock.setsockopt(socket.IPPROTO_TCP, socket.TCP_NODELAY, 1)
sock.connect(('127.0.0.1', 4444))
sock.settimeout(0.5)

time.sleep(3)

# Read boot output
data = b""
try:
    while True:
        chunk = sock.recv(4096)
        data += chunk
except socket.timeout:
    pass

boot = data.decode('utf-8', errors='replace')
boot = re.sub(r'\x1b\[[0-9;]*[a-zA-Z?\[]', '', boot)
print("=== BOOT OUTPUT ===")
for line in boot.split('\n'):
    line = line.strip()
    if line:
        print(f"  {line}")

def send_cmd(cmd, wait=1.0):
    sock.sendall((cmd + '\r\n').encode())
    time.sleep(wait)
    resp = b""
    try:
        while True:
            chunk = sock.recv(4096)
            resp += chunk
    except socket.timeout:
        pass
    text = resp.decode('utf-8', errors='replace')
    text = re.sub(r'\x1b\[[0-9;]*[a-zA-Z?\[]', '', text)
    lines = [l.strip() for l in text.split('\n') if l.strip()]
    return '\n'.join(lines)

print("\n=== ECHO COMMAND ===")
print(send_cmd("echo hello world from ANKH kernel"))

print("\n=== CREATE DIRECTORY ===")
print(send_cmd("mkdir mydir"))

print("\n=== CREATE FILE ===")
print(send_cmd("touch mydir/hello.txt"))

print("\n=== LS mydir ===")
print(send_cmd("ls mydir"))

print("\n=== WRITE TO FILE ===")
print(send_cmd("echo ANKH kernel filesystem works! > mydir/hello.txt"))

print("\n=== READ FILE ===")
print(send_cmd("cat mydir/hello.txt"))

print("\n=== LS ROOT ===")
print(send_cmd("ls"))

print("\n=== HELP ===")
print(send_cmd("help"))

sock.close()
print("\nDone.")