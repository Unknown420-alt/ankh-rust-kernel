## Ring 3 Syscall Issue - Root Cause Analysis (2026-07-03)

### CONFIRMED FACTS
1. iretq SUCCEEDS: VGA marker R3 appears on screen → code at 0x390000 executes
2. syscall FAILS: post-syscall VGA marker K does NOT appear
3. No exceptions visible: no EXC:UD, no EXC:PF, no timer [T] marks
4. EFER.SCE = 0x501 (verified via rdmsr)
5. LSTAR = 0x10668C (verified via print)
6. GDT: CS=0x1B (user code, DPL=3), SS=0x23 (user data, DPL=3)
7. PD[0..3] all have USER bit set (0x4 OR'd into each entry)
8. Shell code at 0x390000 verified correct: first instruction mov rax,0xB8000, first syscall at offset 0x2E/0x34

### DIAGNOSIS
The VGA 'W' marker (written BEFORE syscall in the loop) never appears either. This means the code NEVER REACHES the loop. After the initial VGA writes (R3 at 0xB8000-0xB8002), execution stalls before entering the .Lloop label.

The first instruction of .Lloop is mov word ptr [rax+4], 0x0F57 which writes to 0xB8004. RAX=0xB8000 from earlier instructions. This should be a trivial write to the same 2MB page.

POSSIBLE CAUSES:
(a) The assembler generates incorrect encoding for the loop-start instructions
(b) The .Lloop label is placed at wrong offset in the compiled blob
(c) There's a segmentation or alignment issue specific to ring 3

### NEXT STEP
Use QEMU -d in_asm to get instruction trace around the iretq point. This shows EXACTLY what instructions execute after the CPU enters ring 3.
