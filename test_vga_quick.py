"""Minimal VGA test — serial + monitor on separate sockets."""
import socket, time, subprocess, os

SER_PORT = 7460
MON_PORT = 7461

proc = subprocess.Popen([
    r'C:\Program Files\QEMU\qemu-system-x86_64.exe',
    '-kernel', r'D:\kerneltest1\target\x86_64-unknown-none\release\ankh',
    '-m', '128', '-no-reboot', '-accel', 'tcg',
    '-device', 'VGA',
    '-chardev', f'socket,id=ser,host=127.0.0.1,port={SER_PORT},server=on,wait=on',
    '-serial', 'chardev:ser',
    '-chardev', f'socket,id=mon,host=127.0.0.1,port={MON_PORT},server=on,wait=on',
    '-monitor', 'chardev:mon',
    '-display', 'none',
], stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)

print("QEMU booting with VGA device...")
time.sleep(14)

# Read serial
try:
    s = socket.socket(socket.AF_INET, socket.SOCK_STREAM)
    s.settimeout(3)
    s.connect(('127.0.0.1', SER_PORT))
    data = b''
    try:
        while True:
            chunk = s.recv(4096)
            if chunk: data += chunk
    except: pass
    s.close()
    
    text = data.decode('utf-8', errors='replace')
    print("\n=== VGA/Display lines ===")
    for line in text.split('\n'):
        l = line.strip()
        if l and any(k in l.upper() for k in ['VGA','DISPLAY','BAR','VBE','GRAPHICS','FRAMEBUF']):
            print(f"  {l}")
except Exception as e:
    print(f"Serial error: {e}")

# Screenshot via monitor
screenshot_path = r'D:\kerneltest1\vga_test.ppm'
try:
    mon = socket.socket(socket.AF_INET, socket.SOCK_STREAM)
    mon.settimeout(3)
    mon.connect(('127.0.0.1', MON_PORT))
    time.sleep(0.5)
    try: mon.recv(4096)
    except: pass
    mon.sendall(f"screendump {screenshot_path}\r\n".encode())
    time.sleep(1.5)
    try: mon.recv(4096)
    except: pass
    mon.close()
except Exception as e:
    print(f"Monitor error: {e}")

proc.terminate()
try: proc.wait(timeout=3)
except: proc.kill()

if os.path.exists(screenshot_path):
    sz = os.path.getsize(screenshot_path)
    with open(screenshot_path, 'rb') as f:
        f.readline(); dims = f.readline(); f.readline(); pixels = f.read()
    parts = dims.decode().split()
    w, h = int(parts[0]), int(parts[1])
    print(f"\nScreenshot: {w}x{h}, {sz} bytes")
    chars = " .:-=+*#%@"
    for y in range(0, h, 6):
        row = ""
        for x in range(0, w, 3):
            idx = (y * w + x) * 3
            if idx + 2 < len(pixels):
                bri = (pixels[idx] + pixels[idx+1] + pixels[idx+2]) // 3
                row += chars[min(len(chars)-1, bri * len(chars) // 256)]
        print(row)
else:
    print("No screenshot file")
