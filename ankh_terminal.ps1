# ANKH OS Interactive Terminal
# Launches QEMU with serial-over-TCP, connects from PowerShell for interactive typing
# Usage: .\ankh_terminal.ps1

$ErrorActionPreference = "Stop"
$QEMU_PATH = "C:\Program Files\QEMU\qemu-system-x86_64.exe"
$KERNEL = "D:\kerneltest1\target\x86_64-unknown-none\release\ankh"
$SERIAL_PORT = 7777

# Kill any existing QEMU
Get-Process qemu-system-x86_64 -ErrorAction SilentlyContinue | Stop-Process -Force -ErrorAction SilentlyContinue
Start-Sleep -Seconds 1

Write-Host "=== ANKH OS Interactive Terminal ===" -ForegroundColor Cyan
Write-Host "Starting QEMU with serial TCP on port $SERIAL_PORT..." -ForegroundColor Yellow

# Launch QEMU with VGA graphics + serial over TCP
Start-Process -FilePath $QEMU_PATH -ArgumentList @(
    "-kernel", $KERNEL,
    "-m", "128",
    "-device", "VGA",
    "-no-reboot",
    "-accel", "tcg",
    "-display", "sdl",
    "-chardev", "socket,id=ser0,host=127.0.0.1,port=$SERIAL_PORT,server=on,wait=off",
    "-serial", "chardev:ser0",
    "-monitor", "none"
)

Write-Host "Waiting for kernel boot..." -ForegroundColor Yellow
Start-Sleep -Seconds 10

# Connect to serial
Write-Host "Connecting to serial port $SERIAL_PORT..." -ForegroundColor Green
try {
    $client = New-Object System.Net.Sockets.TcpClient("127.0.0.1", $SERIAL_PORT)
    $stream = $client.GetStream()
    $stream.ReadTimeout = 100
    Write-Host "Connected! Type commands below." -ForegroundColor Green
    Write-Host "Press Ctrl+C to exit." -ForegroundColor DarkGray
    Write-Host ("=" * 50) -ForegroundColor DarkGray
    Write-Host ""
} catch {
    Write-Host "Failed to connect: $_" -ForegroundColor Red
    exit 1
}

# Read any initial output
$buf = New-Object byte[] 4096
try {
    Start-Sleep -Milliseconds 500
    while ($stream.DataAvailable) {
        $n = $stream.Read($buf, 0, 4096)
        if ($n -gt 0) {
            $text = [System.Text.Encoding]::UTF8.GetString($buf, 0, $n)
            Write-Host $text -NoNewline -ForegroundColor White
        }
    }
} catch {}

# Main input loop
try {
    while ($true) {
        # Check for incoming data
        if ($stream.DataAvailable) {
            try {
                $n = $stream.Read($buf, 0, 4096)
                if ($n -gt 0) {
                    $text = [System.Text.Encoding]::UTF8.GetString($buf, 0, $n)
                    Write-Host $text -NoNewline -ForegroundColor White
                }
            } catch {}
        }

        # Check for user input
        if ([Console]::KeyAvailable) {
            $key = [Console]::ReadKey($true)
            
            if ($key.Key -eq "Enter") {
                $bytes = [System.Text.Encoding]::UTF8.GetBytes("`r")
                $stream.Write($bytes, 0, $bytes.Length)
                $stream.Flush()
            } elseif ($key.Key -eq "Backspace") {
                $bytes = [System.Text.Encoding]::UTF8.GetBytes([char]8)
                $stream.Write($bytes, 0, $bytes.Length)
                $stream.Flush()
            } elseif ($key.Key -eq "Escape") {
                break
            } elseif ($key.KeyChar -ne 0) {
                $bytes = [System.Text.Encoding]::UTF8.GetBytes([string]$key.KeyChar)
                $stream.Write($bytes, 0, $bytes.Length)
                $stream.Flush()
            }
        }

        Start-Sleep -Milliseconds 20
    }
} finally {
    Write-Host "`nDisconnecting..." -ForegroundColor Yellow
    $stream.Close()
    $client.Close()
    Write-Host "Done." -ForegroundColor Green
}
