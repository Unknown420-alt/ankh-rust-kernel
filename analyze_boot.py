"""Analyze what SeaBIOS is doing and why our boot sector doesn't execute."""

with open(r"E:\kerneltest1\qemu_debug.log", "r", errors="replace") as f:
    content = f.read()

# Search for "boot" related strings
import re

# Find IPL (Initial Program Load) related messages
for keyword in ["IPL", "boot", "IPL_", "int13", "0x7c00", "7c00"]:
    positions = [m.start() for m in re.finditer(keyword, content, re.IGNORECASE)]
    print(f"\n'{keyword}' found {len(positions)} times")
    for pos in positions[:5]:
        # Show context
        start = max(0, pos - 50)
        end = min(len(content), pos + 100)
        snippet = content[start:end].replace("\n", " | ")
        print(f"  ...{snippet}...")

# Check what happens at the SMM crash - is this preventing boot?
# The SMM crash happens at EIP=0x7d47 which is in SeaBIOS's IPL code
# Look for "int 19" or "int 18" (boot interrupts)
for keyword in ["int 19", "int19", "int 18", "int18", "INT19", "INT18"]:
    positions = [m.start() for m in re.finditer(keyword, content, re.IGNORECASE)]
    if positions:
        print(f"\n'{keyword}' found {len(positions)} times")
        for pos in positions[:3]:
            start = max(0, pos - 100)
            end = min(len(content), pos + 200)
            snippet = content[start:end].replace("\n", " | ")
            print(f"  ...{snippet}...")
