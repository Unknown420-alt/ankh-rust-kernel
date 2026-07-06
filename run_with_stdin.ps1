# Create a background job that sleeps then writes to a temp file
# Use a temp pipe-like file that QEMU reads from
Start-Job -ScriptBlock {
    Start-Sleep -Seconds 30
    # Write help command to a temp file that QEMU's stdin will read
    [System.IO.File]::WriteAllText("D:\kerneltest1\qemu_stdin.txt", "help`n")
}

# Start QEMU reading from stdin - but stdin is consumed immediately
# Instead, just boot and capture output
$proc = Start-Process -FilePath "C:\Program Files\qemu\qemu-system-x86_64.exe" `
    -ArgumentList "-cdrom D:\kerneltest1\ankh_boot.iso -m 128 -nographic -display none -no-reboot -no-shutdown" `
    -PassThru -NoNewWindow

Start-Sleep -Seconds 35

# Try to write to QEMU's stdin via the process
try {
    $proc.StandardInput.BaseStream.Write([System.Text.Encoding]::ASCII.GetBytes("help`n"), 0, 6)
    $proc.StandardInput.BaseStream.Flush()
} catch {
    Write-Output "Could not write to stdin: $_"
}

Start-Sleep -Seconds 5

try { $proc.Kill() } catch {}
