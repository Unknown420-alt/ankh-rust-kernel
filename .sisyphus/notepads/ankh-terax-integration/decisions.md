# Architectural Decisions: Secrets Management

## Decision 1: C-String Interface
- **Context:** Syscall handler only exposes 3 args (rdi, rsi, rdx)
- **Choice:** Use null-terminated C strings for key/value (like do_open)
- **Rationale:** Fits the 3-arg syscall constraint; matches existing kernel patterns

## Decision 2: Fixed-Capacity Static Array
- **Context:** Need global secret storage without dynamic allocation
- **Choice:** Static `[Option<SecretEntry>; 64]` array (OPEN_FILES pattern)
- **Rationale:** No OOM risk; deterministic; matches existing kernel conventions

## Decision 3: Capability-Based Access Control
- **Context:** Need secure access with per-secret granularity
- **Choice:** cap_id parameter + KERNEL_CAP_TABLE.lookup() + per-secret grants
- **Rationale:** Leverages existing capability infrastructure; cap_id=0 for bootstrap

## Decision 4: Owner Namespace via cap_namespace_id
- **Context:** Need to identify secret creator for ownership
- **Choice:** Store owner's capability namespace ID (from Capability.namespace)
- **Rationale:** Works with existing capability system without PID dependency

## Decision 5: Grant System for Delegation
- **Context:** Need to allow non-owners to access secrets
- **Choice:** Per-secret grant list (up to 8 grants, each with cap_id + rights)
- **Rationale:** Simple, verifiable, follows capability delegation pattern
