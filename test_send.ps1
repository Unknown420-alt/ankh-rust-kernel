$ErrorActionPreference = "SilentlyContinue"

# Connect to serial
$tcp = New-Object System.Net.Sockets.TcpClient("127.0.0.1", 1234)
$stream = $tcp.GetStream()
$writer = New-Object System.IO.StreamWriter($stream)
$reader = New-Object System.IO.StreamReader($stream)
$writer.AutoFlush = $true
$stream.ReadTimeout = 200

Start-Sleep -Seconds 2
$buf = New-Object byte[] 8192
while ($stream.DataAvailable) { $reader.Read($buf, 0, 8192) }

# Send "help"
$writer.Write("help`n")
$writer.Flush()
Start-Sleep -Milliseconds 1000
while ($stream.DataAvailable) { $reader.Read($buf, 0, 8192) }

# Screenshot help
$t2 = New-Object System.Net.Sockets.TcpClient("127.0.0.1", 4444)
$s2 = $t2.GetStream(); $w2 = New-Object System.IO.StreamWriter($s2); $s2.ReadTimeout = 5000
$w2.WriteLine("screendump E:\vmtest\kerneltest1\help_cmd.ppm"); $w2.Flush()
Start-Sleep -Milliseconds 500
$w2.WriteLine("quit"); $w2.Flush(); $t2.Close()

# Send "ls"
$writer.Write("ls`n"); $writer.Flush()
Start-Sleep -Milliseconds 1000
while ($stream.DataAvailable) { $reader.Read($buf, 0, 8192) }

# Screenshot ls
$t3 = New-Object System.Net.Sockets.TcpClient("127.0.0.1", 4444)
$s3 = $t3.GetStream(); $w3 = New-Object System.IO.StreamWriter($s3); $s3.ReadTimeout = 5000
$w3.WriteLine("screendump E:\vmtest\kerneltest1\ls_cmd.ppm"); $w3.Flush()
Start-Sleep -Milliseconds 500
$w3.WriteLine("quit"); $w3.Flush(); $t3.Close()

$writer.Close(); $reader.Close(); $stream.Close(); $tcp.Close()

python -c "from PIL import Image; Image.open('E:/vmtest/kerneltest1/help_cmd.ppm').save('E:/vmtest/kerneltest1/help_cmd.png'); Image.open('E:/vmtest/kerneltest1/ls_cmd.ppm').save('E:/vmtest/kerneltest1/ls_cmd.png'); print('Done')"
