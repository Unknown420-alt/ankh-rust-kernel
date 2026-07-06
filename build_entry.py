#!/usr/bin/env python3
"""
Build script that compiles entry.S as a separate object and links it in.
This avoids global_asm! section placement issues.
"""
import subprocess
import os

out_dir = os.path.join(os.environ['OUT_DIR'], '..')
manifest_dir = os.environ['CARGO_MANIFEST_DIR']

def to_wsl(p):
    w = p.replace('\\', '/')
    if len(w) >= 2 and w[1] == ':':
        drive = w[0].lower()
        rest = w[2:]
        return f'/mnt/{drive}{rest}'
    return w

# Compile entry.S as 32-bit (for multiboot compatibility)
entry_src = os.path.join(manifest_dir, 'src', 'arch', 'boot', 'entry.S')
entry_o_wsl = to_wsl(os.path.join(out_dir, 'entry.o'))
entry_src_wsl = to_wsl(entry_src)

result = subprocess.run(
    ['wsl', '--', 'gcc', '-c', '-m32', '-x', 'assembler-with-cpp', '-o', entry_o_wsl, entry_src_wsl],
    capture_output=True, text=True
)
if result.returncode != 0:
    print(f'ERROR: gcc failed: {result.stderr}')
else:
    print(f'entry.o compiled successfully')

# Convert to ELF64
entry_64_wsl = to_wsl(os.path.join(out_dir, 'entry_64.o'))
result = subprocess.run(
    ['wsl', '--', 'objcopy', '-I', 'elf32-i386', '-O', 'elf64-x86-64', entry_o_wsl, entry_64_wsl],
    capture_output=True, text=True
)
if result.returncode != 0:
    print(f'ERROR: objcopy failed: {result.stderr}')
else:
    print(f'entry_64.o created')

# Print section info
result = subprocess.run(
    ['wsl', '--', 'readelf', '-S', entry_64_wsl],
    capture_output=True, text=True
)
print(result.stdout[:500])
