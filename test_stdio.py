import subprocess, time, threading, re

output = bytearray()
def reader(p):
    while True:
        b = p.stdout.read(1)
        if not b: break
        output.append(b)

proc = subprocess.Popen(
    [r"C:\Program Files\qemu\qemu-system-x86_64.exe",
     "-cdrom", r"D:\kerneltest1\ankh_boot.iso",
     "-m", "128", "-serial", "stdio", "-display", "none",
     "-no-reboot", "-no-shutdown"],
    stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=subprocess.DEVNULL
)
t = threading.Thread(target=reader, args=(proc,), daemon=True)
t.start()

print("Waiting 25s...")
time.sleep(25)

boot = bytes(output).decode("utf-8", errors="replace")
# Show last 200 chars of boot
clean = re.sub(r'\x1b\[[0-9;]*[A-Za-z\x3f]?[A-Za-z]?', '', boot)
clean = re.sub(r'[\x00-\x08\x0e-\x1f]', '', clean)
print(f"Boot output: {len(output)} bytes")
if 'Running!' in clean:
    idx = clean.find('Running!')
    print(clean[idx:idx+200])

# Try sending a single byte
print("\nSending 'A'...")
proc.stdin.write(b"A")
proc.stdin.flush()
time.sleep(2)

after = bytes(output).decode("utf-8", errors="replace")
print(f"Total now: {len(output)} bytes")

proc.stdin.close()
proc.terminate()
proc.wait(timeout=5)
