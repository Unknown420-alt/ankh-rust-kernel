"""Test interactive shell by piping stdin to QEMU after a delay."""
import subprocess, time, sys

QEMU = r"C:\Program Files\QEMU\qemu-system-x86_64.exe"
KERNEL = r"D:\kerneltest1\target\x86_64-unknown-none\release\ankh"

proc = subprocess.Popen(
    [QEMU, "-kernel", KERNEL, "-m", "128", "-nographic",
     "-serial", "mon:stdio", "-display", "none", "-accel", "tcg", "-no-reboot"],
    stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=subprocess.DEVNULL
)

# Wait for boot + demo to finish
time.sleep(8)

# Now send commands via stdin pipe
cmds = b"help\nuptime\ncpu\nps\necho interactive works\n"
proc.stdin.write(cmds)
proc.stdin.flush()

# Read output for a few more seconds
time.sleep(5)

# Kill and read remaining output
proc.kill()
out = proc.stdout.read().decode("utf-8", errors="replace")

# Find the last prompt to show interactive results
lines = out.split("\n")
# Find where demo ends (last "/ $ " before interactive)
demo_end = 0
prompt_count = 0
for i, line in enumerate(lines):
    if "/ $" in line:
        prompt_count += 1
        if prompt_count > 14:  # after demo commands
            demo_end = i
            break

if demo_end > 0:
    print("=== INTERACTIVE OUTPUT ===")
    print("\n".join(lines[demo_end:]))
else:
    print("=== FULL OUTPUT (last 1200 chars) ===")
    print(out[-1200:])
