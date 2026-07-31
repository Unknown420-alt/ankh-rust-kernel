$ErrorActionPreference = "SilentlyContinue"

$tcp = New-Object System.Net.Sockets.TcpClient("127.0.0.1", 5555)
$stream = $tcp.GetStream()
$writer = New-Object System.IO.StreamWriter($stream)
$reader = New-Object System.IO.StreamReader($stream)
$writer.AutoFlush = $true
$stream.ReadTimeout = 500

Write-Host "Connected to raw TCP serial on port 5555" -ForegroundColor Green

Start-Sleep -Seconds 2
$buf = New-Object byte[] 8192
while ($stream.DataAvailable) { $reader.Read($buf, 0, 8192) | Out-Null }

Write-Host "`nSending: help" -ForegroundColor Yellow
$writer.Write("help`n")
$writer.Flush()
Start-Sleep -Milliseconds 1500

$resp = ""
while ($stream.DataAvailable) {
    $n = $reader.Read($buf, 0, 8192)
    if ($n -gt 0) { $resp += [System.Text.Encoding]::ASCII.GetString($buf, 0, $n) }
}
Write-Host $resp

# Screenshot
$t2 = New-Object System.Net.Sockets.TcpClient("127.0.0.1", 4444)
$s2 = $t2.GetStream(); $w2 = New-Object System.IO.StreamWriter($s2); $s2.ReadTimeout = 5000
$w2.WriteLine("screendump E:\vmtest\kerneltest1\raw_help.ppm"); $w2.Flush()
Start-Sleep -Milliseconds 500
$w2.WriteLine("quit"); $w2.Flush(); $t2.Close()

Write-Host "`nSending: ls" -ForegroundColor Yellow
$writer.Write("ls`n")
$writer.Flush()
Start-Sleep -Milliseconds 1500

$resp2 = ""
while ($stream.DataAvailable) {
    $n = $reader.Read($buf, 0, 8192)
    if ($n -gt 0) { $resp2 += [System.Text.Encoding]::ASCII.GetString($buf, 0, $n) }
}
Write-Host $resp2

# Screenshot
$t3 = New-Object System.Net.Sockets.TcpClient("127.0.0.1", 4444)
$s3 = $t3.GetStream(); $w3 = New-Object System.IO.StreamWriter($s3); $s3.ReadTimeout = 5000
$w3.WriteLine("screendump E:\vmtest\kerneltest1\raw_ls.ppm"); $w3.Flush()
Start-Sleep -Milliseconds 500
$w3.WriteLine("quit"); $w3.Flush(); $t3.Close()

$writer.Close(); $reader.Close(); $stream.Close(); $tcp.Close()

python -c "from PIL import Image; Image.open('E:/vmtest/kerneltest1/raw_help.ppm').save('E:/vmtest/kerneltest1/raw_help.png'); Image.open('E:/vmtest/kerneltest1/raw_ls.ppm').save('E:/vmtest/kerneltest1/raw_ls.png'); print('Done')"
