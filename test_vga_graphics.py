"""Test VGA graphics mode - runs QEMU with VGA device, captures screenshot."""
import socket, time, subprocess, sys, os

# Start QEMU with VGA device (no -nographic) and monitor on TCP
proc = subprocess.Popen([
    r'C:\Program Files\QEMU\qemu-system-x86_64.exe',
    '-kernel', r'D:\kerneltest1\target\x86_64-unknown-none\release\ankh',
    '-m', '128', '-no-reboot', '-accel', 'tcg',
    '-device', 'VGA',  # VGA graphics device
    '-chardev', 'socket,id=ser,host=127.0.0.1,port=7452,server=on,wait=on',
    '-serial', 'chardev:ser',
    '-chardev', 'socket,id=mon,host=127.0.0.1,port=7453,server=on,wait=on',
    '-monitor', 'chardev:mon',
    '-display', 'none',
], stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)

print("QEMU starting with VGA device...")
time.sleep(12)  # Wait for boot

# Connect to serial port to read kernel output
try:
    ser = socket.socket(socket.AF_INET, socket.SOCK_STREAM)
    ser.settimeout(2)
    ser.connect(('127.0.0.1', 7452))
    
    # Drain serial output
    output = b''
    try:
        while True:
            chunk = ser.recv(65536)
            if chunk:
                output += chunk
    except:
        pass
    
    text = output.decode('utf-8', errors='replace')
    print("\n=== Serial Output ===")
    # Look for VGA/graphics related lines
    for line in text.split('\n'):
        line = line.strip()
        if any(k in line.upper() for k in ['VGA', 'DISPLAY', 'GRAPHICS', 'FRAMEBUF', 'VBE', 'PCI', 'BAR0', 'TEXT MODE', 'ANKH']):
            print(f"  {line}")
    
    ser.close()
except Exception as e:
    print(f"Serial read failed: {e}")

# Connect to QEMU monitor and capture screenshot
try:
    mon = socket.socket(socket.AF_INET, socket.SOCK_STREAM)
    mon.settimeout(3)
    mon.connect(('127.0.0.1', 7453))
    time.sleep(0.5)
    
    # Read monitor greeting
    try:
        mon.recv(4096)
    except:
        pass
    
    # Take screenshot
    screenshot_path = r'D:\kerneltest1\vga_screenshot.ppm'
    mon.sendall(f"screendump {screenshot_path}\r\n".encode())
    time.sleep(1)
    
    # Read response
    try:
        resp = mon.recv(4096)
        print(f"\nMonitor response: {resp.decode('utf-8', errors='replace').strip()}")
    except:
        pass
    
    # Convert PPM to text art if screenshot was taken
    if os.path.exists(screenshot_path):
        size = os.path.getsize(screenshot_path)
        print(f"\nScreenshot saved: {screenshot_path} ({size} bytes)")
        
        # Read PPM header
        with open(screenshot_path, 'rb') as f:
            header = f.readline()  # P6
            dims = f.readline()    # width height
            maxval = f.readline()  # 255
            pixels = f.read()
        
        parts = dims.decode().strip().split()
        if len(parts) >= 2:
            w, h = int(parts[0]), int(parts[1])
            print(f"Image size: {w}x{h}")
            
            # Convert to ASCII art (sample every 8th pixel)
            if len(pixels) >= w * h * 3:
                print("\n=== VGA Display Preview (ASCII) ===")
                chars = " .:-=+*#%@"
                for y in range(0, h, 8):
                    row = ""
                    for x in range(0, w, 4):
                        idx = (y * w + x) * 3
                        r, g, b = pixels[idx], pixels[idx+1], pixels[idx+2]
                        brightness = (r + g + b) / 3
                        ci = min(len(chars) - 1, int(brightness / 256 * len(chars)))
                        row += chars[ci]
                    print(f"  {row}")
                print("=== End Preview ===\n")
            else:
                print(f"Pixel data truncated: got {len(pixels)}, expected {w*h*3}")
    else:
        print("\nScreenshot file not created")
    
    mon.close()
except Exception as e:
    print(f"Monitor connection failed: {e}")

# Cleanup
proc.terminate()
try:
    proc.wait(timeout=3)
except:
    proc.kill()

print("\nTest complete.")
