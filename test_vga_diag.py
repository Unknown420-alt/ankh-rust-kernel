"""Test VGA graphics - read full serial output to diagnose VBE status."""
import socket, time, subprocess, os

proc = subprocess.Popen([
    r'C:\Program Files\QEMU\qemu-system-x86_64.exe',
    '-kernel', r'D:\kerneltest1\target\x86_64-unknown-none\release\ankh',
    '-m', '128', '-no-reboot', '-accel', 'tcg',
    '-device', 'VGA',
    '-chardev', 'socket,id=ser,host=127.0.0.1,port=7454,server=on,wait=on',
    '-serial', 'chardev:ser',
    '-monitor', 'none',
    '-display', 'none',
], stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)

print("QEMU starting...")
time.sleep(15)  # Wait longer

try:
    s = socket.socket(socket.AF_INET, socket.SOCK_STREAM)
    s.settimeout(3)
    s.connect(('127.0.0.1', 7454))
    
    output = b''
    try:
        while True:
            chunk = s.recv(65536)
            if chunk:
                output += chunk
    except socket.timeout:
        pass
    
    text = output.decode('utf-8', errors='replace')
    print(f"\n=== Full Serial Output ({len(text)} bytes) ===")
    # Print all lines
    for line in text.split('\n'):
        line = line.rstrip()
        if line:
            print(f"  {line}")
    print("=== End Output ===")
    s.close()
except Exception as e:
    print(f"Error: {e}")

proc.terminate()
try:
    proc.wait(timeout=3)
except:
    proc.kill()
