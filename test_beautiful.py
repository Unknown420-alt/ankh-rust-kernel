"""Capture beautiful desktop screenshot."""
import subprocess, time, os

proc = subprocess.Popen([
    r'C:\Program Files\QEMU\qemu-system-x86_64.exe',
    '-kernel', r'D:\kerneltest1\target\x86_64-unknown-none\release\ankh',
    '-m', '128', '-no-reboot', '-accel', 'tcg',
    '-device', 'VGA', '-display', 'none', '-monitor', 'stdio',
], stdin=subprocess.PIPE, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)

time.sleep(10)
ppm = r'D:\kerneltest1\beautiful.ppm'
proc.stdin.write(f"screendump {ppm}\r\n".encode())
proc.stdin.flush()
time.sleep(2)
proc.stdin.write(b"quit\r\n")
proc.stdin.flush()
try: proc.wait(timeout=5)
except: proc.kill()

if os.path.exists(ppm):
    with open(ppm, 'rb') as f:
        f.readline(); dims = f.readline(); f.readline(); pixels = f.read()
    parts = dims.decode().split()
    w, h = int(parts[0]), int(parts[1])
    chars = " .:-=+*#%@"
    for y in range(0, h, 4):
        row = ""
        for x in range(0, w, 2):
            idx = (y * w + x) * 3
            if idx + 2 < len(pixels):
                bri = (pixels[idx] + pixels[idx+1] + pixels[idx+2]) // 3
                row += chars[min(len(chars)-1, bri * len(chars) // 256)]
        print(row)
