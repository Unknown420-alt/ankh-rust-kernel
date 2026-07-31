import os, time, msvcrt

# Open the named pipe for writing
try:
    pipe_in = open(r'\\.\pipe\ankh_serial-in', 'wb')
    pipe_out = open(r'\\.\pipe\ankh_serial-out', 'rb')
    print("Pipes opened")
except Exception as e:
    print(f"Error opening pipes: {e}")
    exit(1)

# Read any boot output first
time.sleep(2)
try:
    boot = pipe_out.read(8192)
    print("Boot data read:", len(boot), "bytes")
except:
    pass

# Send commands
cmds = [
    "echo hello world from ANKH kernel",
    "ls",
    "mkdir mydir",
    "ls",
    "touch mydir/hello.txt",
    "echo ANKH kernel works great > mydir/hello.txt",
    "cat mydir/hello.txt",
    "ls",
    "help",
    "version",
    "cpu",
    "mem",
]

for cmd in cmds:
    pipe_in.write((cmd + '\r').encode())
    pipe_in.flush()
    time.sleep(1.5)

# Read all output
time.sleep(2)
try:
    output = pipe_out.read(65536)
    text = output.decode('utf-8', errors='replace')
    import re
    text = re.sub(r'\x1b\[[0-9;]*[a-zA-Z?\[]', '', text)
    print("=" * 60)
    print("COMPLETE KERNEL OUTPUT")
    print("=" * 60)
    print(text)
except Exception as e:
    print(f"Error reading output: {e}")

pipe_in.close()
pipe_out.close()