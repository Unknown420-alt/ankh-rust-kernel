import subprocess, time, threading, re

output_chunks = []

def read_output(proc):
    while True:
        chunk = proc.stdout.read(1)
        if not chunk:
            break
        output_chunks.append(chunk)

proc = subprocess.Popen(
    [r"C:\Program Files\qemu\qemu-system-x86_64.exe",
     "-cdrom", r"D:\kerneltest1\ankh_boot.iso",
     "-m", "128", "-nographic", "-display", "none",
     "-no-reboot", "-no-shutdown"],
    stdin=subprocess.PIPE,
    stdout=subprocess.PIPE,
    stderr=subprocess.DEVNULL
)

reader = threading.Thread(target=read_output, args=(proc,), daemon=True)
reader.start()

print("Waiting 30s for kernel boot...")
time.sleep(30)

# In -nographic mode, stdin goes to serial by default. No Ctrl-A c needed.
print("Sending help...")
for ch in b"help":
    proc.stdin.write(bytes([ch]))
    proc.stdin.flush()
    time.sleep(1)

proc.stdin.write(b"\n")
proc.stdin.flush()
time.sleep(5)

proc.stdin.close()
proc.terminate()
proc.wait(timeout=5)

full = b"".join(output_chunks).decode("utf-8", errors="replace")
clean = re.sub(r'\x1b\[[0-9;]*[A-Za-z]', '', full)
clean = re.sub(r'\x1b\[\?25[hl]', '', clean)
clean = re.sub(r'\x1b\[2J', '', clean)
clean = re.sub(r'\x1b\[[0-9;]*H', '', clean)
clean = re.sub(r'\x1b\[[0-9;]*m', '', clean)
clean = re.sub(r'[\x00-\x08\x0e-\x1f\x7f-\x9f]', '', clean)

idx = clean.find("Running!")
if idx >= 0:
    print(clean[idx:])
else:
    idx = clean.find("ANKH Shell")
    if idx >= 0:
        print(clean[idx:])
    else:
        print(f"Size: {len(full)}")
        print(clean[-500:])
