/// Context Switch Assembly for ANKH Kernel
/// Switches between tasks by saving/restoring CPU registers

.section .text

/// Switch from old task to new task
/// Args: rdi = pointer to old context, rsi = pointer to new context, rdx = new CR3 value
/// Returns: nothing
.global context_switch
.type context_switch, @function
context_switch:
    # Save all callee-saved registers
    pushq %rbp
    pushq %rbx
    pushq %r12
    pushq %r13
    pushq %r14
    pushq %r15
    
    # Save current RSP to old context
    movq %rsp, (%rdi)
    
    # Load new RSP from new context
    movq (%rsi), %rsp
    
    # Switch CR3 for new process's page tables
    # rdx contains the new CR3 value (passed from scheduler)
    movq %rdx, %cr3
    
    # Restore all callee-saved registers
    popq %r15
    popq %r14
    popq %r13
    popq %r12
    popq %rbx
    popq %rbp
    
    ret

/// Switch from kernel to user mode
/// Args: rdi = user stack, rsi = user entry point
.global switch_to_user
.type switch_to_user, @function
switch_to_user:
    # Set up user segment registers
    movq $0x23, %rax    # User data segment
    movq %rax, %ds
    movq %rax, %es
    movq %rax, %fs
    movq %rax, %gs
    
    # Set up stack for iret
    pushq $0x23         # User data segment selector
    pushq %rdi         # User stack pointer
    pushq $0x200       # RFLAGS with interrupt flag
    pushq $0x1B        # User code segment selector (with RPL)
    pushq %rsi         # User entry point (RIP)
    
    # Load kernel GDT and switch to user mode
    movq $0x10, %eax   # Kernel data segment
    movq %eax, %ds
    movq %eax, %es
    
    iretq

/// Syscall entry point
.global syscall_entry
.type syscall_entry, @function
syscall_entry:
    # Save user state
    pushq %r11         # RFLAGS
    pushq %rcx         # RIP (clobbered by syscall)
    pushq %rax         # Syscall number
    
    # Set up kernel stack
    movq %rsp, %gs:0x0  # Save user RSP
    
    # Switch to kernel GDT
    movq $0x10, %rax
    movq %rax, %ds
    movq %rax, %es
    
    # Call syscall handler (will be defined in Rust)
    call syscall_handler
    
    # Restore user state
    popq %rax
    popq %rcx
    popq %r11
    
    # Return to user mode
    sysretq
