## Process Management Commands (ps/kill) - Wave 3, Task 14

### Changes Made
- **File**: `src/userspace/shell.rs`
- Added `ps` command - iterates PROCESSES table, displays PID/STATE/NAME
- Added `kill <pid>` command - calls `kill_process(pid, 9)` (SIGKILL)
- Both commands added to main dispatch (`handle_command`) and pipe handler (`execute_command`)
- Help text updated with both commands

### Architecture
- `ps` reads from global `PROCESSES` array via `get_process_by_index(i)`
- `kill` delegates to `crate::kernel::process::kill_process(pid, signal)`
- Process states mapped: Running→RUNNING, Sleeping→SLEEP, Stopped→STOP, Zombie→ZOMBIE, Created→CREATED
- PID parsing is inline (manual byte iteration, no stdlib)
- Invalid/nonexistent PID handling in kill with error message
- Commands take `&self` (read-only on shell state)
