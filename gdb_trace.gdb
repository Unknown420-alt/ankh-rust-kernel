# ANKH Kernel GDB Debug Script for Ring 3 Tracing
# Run: C:\MinGW\bin\gdb.exe -batch -x D:\kerneltest1\gdb_trace.gdb

set disassembly-flavor intel
set pagination off

# Connect to QEMU
target remote :1234
file D:\kerneltest1\target\x86_64-unknown-none\release\ankh

# Break at key points
break *crate::arch::context::enter_user_mode
break *crate::arch::context::syscall_entry
break *0x390000

echo \n=== Resuming boot ===\n
continue

# We should hit enter_user_mode when 'ring3' is typed
# But since we can't type interactively, let's check the register state
echo \n=== enter_user_mode reached ===\n
echo RDI (entry): \n
info registers rdi
echo RSI (stack_top): \n  
info registers rsi
echo RDX (cr3): \n
info registers rdx
echo CR3: \n
info registers cr3

# Check if PD[1] has USER bit
echo \n=== Checking page table USER bit ===\n
# Walk PML4 -> PDPT -> PD to check PD[1]
set $pml4 = (unsigned long long *)$rdx
set $pdpt_addr = (*$pml4) & 0x000FFFFFFFFFF000ULL
set $pdpt = (unsigned long long *)$pdpt_addr
set $pd_addr = (*$pdpt) & 0x000FFFFFFFFFF000ULL
set $pd = (unsigned long long *)$pd_addr
echo PD[0]: \n
x/1gx $pd
echo PD[1]: \n
x/1gx $pd+1
echo PD[2]: \n
x/1gx $pd+2
echo PD[3]: \n
x/1gx $pd+3

# Set hardware watch on user code at 0x390000 to see when it executes
echo \n=== Setting watch on user code ===\n
watch *0x390000
echo Watching 0x390000 for execution...

# Now continue - the iretq will jump to 0x390000
continue

# If we hit the watchpoint at 0x390000, the shell code IS executing
echo \n=== User code at 0x390000 is executing! ===\n
echo RIP:\n
info registers rip
echo RSP:\n
info registers rsp
echo CS:\n
info registers cs

# Step through a few instructions to see what the shell does
echo \n=== Stepping user code ===\n
stepi 5
echo RIP after 5 steps:\n
info registers rip

# Check if syscall instruction is about to execute
echo \n=== Checking next instruction ===\n
x/3i $rip

# Continue to the syscall entry
echo \n=== Continuing to syscall entry ===\n
continue

echo \n=== Reached syscall_entry ===\n
echo RAX (syscall number):\n
info registers rax
echo RDI (arg1):\n
info registers rdi
echo RSI (arg2 - buf ptr):\n
info registers rsi
echo RDX (arg3 - count):\n
info registers rdx
echo RIP (should be in syscall_entry):\n
info registers rip

# Step through the arg remapping
echo \n=== Stepping arg remap ===\n
stepi 20
echo RDI after remap (should be syscall num):\n
info registers rdi
echo RSI after remap (should be arg1):\n
info registers rsi
echo RDX after remap (should be arg2):\n
info registers rdx

echo \n=== Done tracing. Continuing to let kernel run ===\n
continue
