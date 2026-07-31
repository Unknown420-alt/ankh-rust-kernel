# ANKH Kernel GDB Debug Script for Ring 3 Tracing
# Usage: gdb -x D:\kerneltest1\gdb_ring3.gdb

# Connect to QEMU GDB server
target remote :1234

# Load kernel symbols
file D:\kerneltest1\target\x86_64-unknown-none\release\ankh

# Set disassembly flavor to Intel
set disassembly-flavor intel

# Break at enter_user_mode — this is where iretq happens
break *crate::arch::context::enter_user_mode

# Break at syscall_entry — this is where ring 3 syscalls land
break *crate::arch::context::syscall_entry

# Also break at the user shell start (first instruction after iretq)
break *0x390000

# Continue boot (QEMU is paused with -S)
echo Resuming boot...\n
continue

# At this point the kernel has booted and we're at a prompt
# The kernel shell is running. We need to type 'ring3' to trigger the transition.
# Since we can't type interactively, let's set a breakpoint that fires after
# 'ring3' is typed. Instead, let's just continue and check what happens at enter_user_mode.

echo \n=== At enter_user_mode — checking args ===\n
echo CR3 before iretq:\n
info registers cr3
echo RSP before iretq:\n
info registers rsp

# Step into the iretq
echo \n=== Stepping through enter_user_mode ===\n
# The function has asm with iretq. We can't step instruction by instruction easily.
# Let's just check if we reach the user code at 0x390000.
# Set a temporary breakpoint at syscall_entry to see if syscall works
echo Setting breakpoint at syscall_entry...\n
break *crate::arch::context::syscall_entry
echo Continuing to first syscall from ring 3...\n
continue

# If we reach here, syscall_entry was hit — the syscall works!
echo \n=== HIT syscall_entry! Syscall from ring 3 works! ===\n
echo Syscall number:\n
info registers rax
echo Arg1 (rdi):\n
info registers rdi
echo Arg2 (rsi - buffer ptr):\n
info registers rsi
echo Arg3 (rdx - count):\n
info registers rdx

# Continue to let the syscall complete and return to ring 3
echo \n=== Continuing after syscall handler ===\n
continue
