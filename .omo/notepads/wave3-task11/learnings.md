# Wave 3, Task 11 - Shell mkdir/touch commands

## Summary
Fixed shell `mkdir` and `touch` commands with proper path validation and error messages.

## Changes Made
- **File**: `src/userspace/shell.rs`
- Added `split_path()` helper to decompose paths into (parent, name) tuples
- Added `check_parent_dir()` helper to validate parent directory exists (handles both `/name` and `name` formats for compatibility with init-created root dirs)

### cmd_mkdir improvements:
- Checks if target path already exists → "File exists"
- Validates parent directory exists → "No such file or directory"
- Validates parent is a directory (not a file) → "Not a directory"
- Silent on success (Unix convention)
- Rejects `/` as target

### cmd_touch improvements:
- If file exists, no-op (like real touch update behavior)
- Rejects `/` as target → "Is a directory"
- Validates parent directory exists → "No such file or directory"
- Validates parent is a directory → "Not a directory"
- Silent on success (Unix convention)

## Key Details
- RAMFS is a flat filesystem - entries stored by full name path
- Init-created dirs (`bin`, `etc`, `home`, etc.) stored without leading `/`
- User-created entries via mkdir/touch include leading `/` in their names
- `check_parent_dir()` handles this inconsistency by trying both lookup forms
- Build passes: `cargo build --release` compiles successfully
