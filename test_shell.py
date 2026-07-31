import socket
import time
import sys

sock = socket.socket(socket.AF_INET, socket.SOCK_STREAM)
sock.settimeout(2)
sock.connect(('127.0.0.1', 4321))

def send_cmd(cmd):
    print(f'>>> {cmd}')
    sock.sendall((cmd + '\r\n').encode())
    time.sleep(0.5)
    data = b''
    try:
        while True:
            chunk = sock.recv(4096)
            if not chunk:
                break
            data += chunk
    except socket.timeout:
        pass
    output = data.decode('utf-8', errors='replace')
    print(output)
    return output

cmds = ['help', 'ls', 'uname', 'whoami', 'hostname', 'uptime', 'mem', 'version', 'ps']
for cmd in cmds:
    send_cmd(cmd)
    time.sleep(0.3)

sock.close()
print('=== Test complete ===')
