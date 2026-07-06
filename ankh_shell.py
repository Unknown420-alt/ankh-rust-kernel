import subprocess, time, socket, re, sys, os

def strip_ansi(text):
    text = re.sub(r'\x1b\[[0-9;]*[A-Za-z]', '', text)
    text = re.sub(r'\x1b\[\?25[hl]', '', text)
    text = re.sub(r'\x1b\[2J', '', text)
    text = re.sub(r'\x1b\[[0-9;]*H', '', text)
    text = re.sub(r'\x1b\[[0-9;]*m', '', text)
    text = re.sub(r'[\x00-\x08\x0e-\x1f\x7f-\x9f]', '', text)
    return text

def recv_all(sock, timeout=2):
    data = b""
    sock.settimeout(timeout)
    try:
        while True:
            chunk = sock.recv(4096)
            if not chunk:
                break
            data += chunk
    except socket.timeout:
        pass
    return data

print("Starting ANKH kernel...")
proc = subprocess.Popen(
    [r"C:\Program Files\qemu\qemu-system-x86_64.exe",
     "-cdrom", r"D:\kerneltest1\ankh_boot.iso",
     "-m", "128",
     "-nographic",
     "-chardev", "socket,id=ser0,host=127.0.0.1,port=4321,server=on,wait=off",
     "-serial", "chardev:ser0",
     "-display", "none",
     "-no-reboot", "-no-shutdown"],
    stdin=subprocess.DEVNULL, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL
)

print("Connecting to serial socket...")
time.sleep(2)
ser = socket.socket(socket.AF_INET, socket.SOCK_STREAM)
ser.settimeout(3)
ser.connect(('127.0.0.1', 4321))
print("Connected. Waiting for kernel boot...")
time.sleep(35)

# Read boot output
boot_data = recv_all(ser, timeout=3)
boot_text = strip_ansi(boot_data.decode("utf-8", errors="replace"))
lines = [l for l in boot_text.split('\n') if l.strip()]
for l in lines[-3:]:
    print(l)

print("\n=== ANKH Shell Interactive ===")
print("Type commands. Type 'exit' to quit.\n")

try:
    while True:
        cmd = input("ANKH> ")
        if cmd.strip() == "exit":
            break
        
        # Send each byte to the serial socket (goes to UART RX)
        for ch in cmd:
            ser.sendall(bytes([ord(ch)]))
        ser.sendall(b"\r")
        
        # Wait and collect response
        time.sleep(2)
        resp = recv_all(ser, timeout=2)
        resp_text = strip_ansi(resp.decode("utf-8", errors="replace"))
        
        # Filter out prompt repetitions — show only unique content
        lines = resp_text.split('\n')
        output_lines = []
        for line in lines:
            stripped = line.strip()
            if stripped and stripped != "/ $" and stripped != "/ $":
                output_lines.append(stripped)
        
        if output_lines:
            for l in output_lines:
                print(l)

except (KeyboardInterrupt, EOFError):
    print("\n")

ser.close()
proc.terminate()
proc.wait(timeout=5)
print("Shell closed.")
