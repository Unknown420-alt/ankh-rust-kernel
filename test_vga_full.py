"""Get ALL serial output to diagnose VGA framebuffer state."""
import socket, time, subprocess

proc = subprocess.Popen([
    r'C:\Program Files\QEMU\qemu-system-x86_64.exe',
    '-kernel', r'D:\kerneltest1\target\x86_64-unknown-none\release\ankh',
    '-m', '128', '-no-reboot', '-accel', 'tcg',
    '-device', 'VGA',
    '-chardev', 'socket,id=ser,host=127.0.0.1,port=7462,server=on,wait=on',
    '-serial', 'chardev:ser',
    '-monitor', 'none',
    '-display', 'none',
], stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)

time.sleep(14)
try:
    s = socket.socket(socket.AF_INET, socket.SOCK_STREAM)
    s.settimeout(3)
    s.connect(('127.0.0.1', 7462))
    data = b''
    try:
        while True:
            chunk = s.recv(4096)
            if chunk: data += chunk
    except: pass
    s.close()
    text = data.decode('utf-8', errors='replace')
    # Print ALL lines
    for line in text.split('\n'):
        l = line.strip()
        if l:
            print(l)
except Exception as e:
    print(f"Error: {e}")

proc.terminate()
try: proc.wait(timeout=3)
except: proc.kill()
