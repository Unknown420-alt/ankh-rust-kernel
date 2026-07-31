# Test keyboard input using QEMU -nographic with monitor commands via stdin
$serialLog = "E:\vmtest\kerneltest1\test_serial.log"
$cmdFile = "E:\vmtest\kerneltest1\monitor_cmds.txt"

if (Test-Path $serialLog) { Remove-Item $serialLog }

# Build monitor command file with delays using QEMU's "sleep" alternative
# QEMU monitor doesn't have "sleep", but we can use "info status" as a no-op
$cmds = @()
# Wait commands (no-op commands to create delay)
for ($i = 0; $i -lt 8; $i++) { $cmds += "info status" }

# Type "help"
foreach ($k in @("h","e","l","p")) { $cmds += "sendkey $k 50" }
$cmds += "sendkey ret 50"
# Wait
for ($i = 0; $i -lt 5; $i++) { $cmds += "info status" }

# Type "uptime"
foreach ($k in @("u","p","t","i","m","e")) { $cmds += "sendkey $k 50" }
$cmds += "sendkey ret 50"
for ($i = 0; $i -lt 5; $i++) { $cmds += "info status" }

# Type "version"
foreach ($k in @("v","e","r","s","i","o","n")) { $cmds += "sendkey $k 50" }
$cmds += "sendkey ret 50"
for ($i = 0; $i -lt 5; $i++) { $cmds += "info status" }

# Type "ps"
foreach ($k in @("p","s")) { $cmds += "sendkey $k 50" }
$cmds += "sendkey ret 50"
for ($i = 0; $i -lt 5; $i++) { $cmds += "info status" }

# Type "mem"
foreach ($k in @("m","e","m")) { $cmds += "sendkey $k 50" }
$cmds += "sendkey ret 50"
for ($i = 0; $i -lt 5; $i++) { $cmds += "info status" }

$cmds += "quit"
$cmds | Out-File $cmdFile -Encoding ascii

Write-Host "Commands written to $cmdFile ($($cmds.Count) lines)"
Write-Host "Starting QEMU with -nographic..."

# Launch QEMU with -nographic (serial+monitor on stdio)
# Capture ALL output (both monitor and serial)
$proc = Start-Process -FilePath "C:\Program Files\qemu\qemu-system-x86_64.exe" `
    -ArgumentList @(
        "-cdrom", "E:\vmtest\kerneltest1\ankh_gp_fix.iso",
        "-m", "128",
        "-nographic",
        "-no-reboot"
    ) -RedirectStandardInput $cmdFile `
    -RedirectStandardOutput "E:\vmtest\kerneltest1\qemu_output.txt" `
    -RedirectStandardError "E:\vmtest\kerneltest1\qemu_errors.txt" `
    -PassThru -NoNewWindow

Write-Host "QEMU started (PID: $($proc.Id)). Running commands..."
$proc.WaitForExit(30000)

Write-Host "`n=== QEMU STDOUT (serial + monitor) ==="
if (Test-Path "E:\vmtest\kerneltest1\qemu_output.txt") {
    Get-Content "E:\vmtest\kerneltest1\qemu_output.txt" -ErrorAction SilentlyContinue |
        Where-Object { $_ -notmatch "^\(qemu\)" -and $_ -notmatch "^\[K" -and $_ -match "\[.*\]" } |
        Select-Object -Last 40
}

Write-Host "`n=== DONE ==="
