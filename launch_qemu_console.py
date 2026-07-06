"""Launch QEMU in its own console for interactive serial I/O."""
import subprocess, time, sys, os, threading

kernel = "/mnt/d/kerneltest1/ankh.bin"

# Launch QEMU in its OWN console window (not piped)
# This gives QEMU direct access to a real console for stdio
proc = subprocess.Popen(
    ["wsl", "bash", "-c",
     f"qemu-system-x86_64 -kernel {kernel} -m 128 -serial stdio -no-reboot -display none"],
    creationflags=subprocess.CREATE_NEW_CONSOLE if sys.platform == 'win32' else 0
)

print(f"QEMU launched in separate console (PID {proc.pid})")
print("Switch to the QEMU console window and type commands there.")
print("Waiting 15 seconds for boot...")
time.sleep(15)

# Try to read from the process
try:
    remaining = proc.poll()
    if remaining is not None:
        print(f"QEMU exited with code {remaining}")
    else:
        print("QEMU is still running - use the QEMU console window")
except:
    pass
