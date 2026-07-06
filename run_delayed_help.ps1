Start-Job -ScriptBlock {
    Start-Sleep -Seconds 30
    "help" | Out-File -FilePath "\\.\pipe\ankh_input" -Encoding ascii -ErrorAction SilentlyContinue
}

$proc = Start-Process -FilePath "C:\Program Files\qemu\qemu-system-x86_64.exe" `
    -ArgumentList "-cdrom D:\kerneltest1\ankh_boot.iso -m 128 -nographic -display none -no-reboot -no-shutdown" `
    -PassThru

Start-Sleep -Seconds 35
try { $proc.Kill() } catch {}
Start-Sleep -Seconds 1
