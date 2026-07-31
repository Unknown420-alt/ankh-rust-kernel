# Test script: send commands and take screenshots
$ErrorActionPreference = "SilentlyContinue"

# Connect to serial
$tcp = New-Object System.Net.Sockets.TcpClient("127.0.0.1", 1234)
$stream = $tcp.GetStream()
$writer = New-Object System.IO.StreamWriter($stream)
$writer.AutoFlush = $true
$reader = New-Object System.IO.StreamReader($stream)
$stream.ReadTimeout = 500

Start-Sleep -Seconds 1

# Read boot output
$buf = New-Object byte[] 8192
while ($stream.DataAvailable) {
    $n = $reader.Read($buf, 0, 8192)
}

# Send "help"
Write-Host "Sending: help" -ForegroundColor Yellow
$writer.Write("help`n")
Start-Sleep -Milliseconds 500

# Read response
while ($stream.DataAvailable) {
    $n = $reader.Read($buf, 0, 8192)
    if ($n -gt 0) { Write-Host -NoNewline ([System.Text.Encoding]::ASCII.GetString($buf, 0, $n)) }
}

# Screenshot after help
$tcp2 = New-Object System.Net.Sockets.TcpClient("127.0.0.1", 4444)
$s2 = $tcp2.GetStream()
$w2 = New-Object System.IO.StreamWriter($s2)
$s2.ReadTimeout = 5000
$w2.WriteLine("screendump E:\vmtest\kerneltest1\test_help.ppm")
$w2.Flush()
Start-Sleep -Milliseconds 500
$w2.WriteLine("quit")
$w2.Flush()
$tcp2.Close()

# Send "ls"
Write-Host "`nSending: ls" -ForegroundColor Yellow
$writer.Write("ls`n")
Start-Sleep -Milliseconds 500

# Read response
while ($stream.DataAvailable) {
    $n = $reader.Read($buf, 0, 8192)
    if ($n -gt 0) { Write-Host -NoNewline ([System.Text.Encoding]::ASCII.GetString($buf, 0, $n)) }
}

# Screenshot after ls
$tcp3 = New-Object System.Net.Sockets.TcpClient("127.0.0.1", 4444)
$s3 = $tcp3.GetStream()
$w3 = New-Object System.IO.StreamWriter($s3)
$s3.ReadTimeout = 5000
$w3.WriteLine("screendump E:\vmtest\kerneltest1\test_ls.ppm")
$w3.Flush()
Start-Sleep -Milliseconds 500
$w3.WriteLine("quit")
$w3.Flush()
$tcp3.Close()

# Cleanup
$writer.Close()
$reader.Close()
$stream.Close()
$tcp.Close()

Write-Host "`nDone! Converting screenshots..." -ForegroundColor Green
