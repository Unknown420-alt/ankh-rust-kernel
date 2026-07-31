@echo off
echo Testing commands via QEMU monitor...

REM Send "help" keys
echo Sending help...
echo sendkey h | powershell -c "$c=New-Object Net.Sockets.TcpClient('127.0.0.1',4444);$s=$c.GetStream();$w=New-Object IO.StreamWriter($s);$w.WriteLine('sendkey h');$w.Flush();Start-Sleep -Milliseconds 100;$w.Close();$s.Close();$c.Close()"
echo sendkey e | powershell -c "$c=New-Object Net.Sockets.TcpClient('127.0.0.1',4444);$s=$c.GetStream();$w=New-Object IO.StreamWriter($s);$w.WriteLine('sendkey e');$w.Flush();Start-Sleep -Milliseconds 100;$w.Close();$s.Close();$c.Close()"
echo sendkey l | powershell -c "$c=New-Object Net.Sockets.TcpClient('127.0.0.1',4444);$s=$c.GetStream();$w=New-Object IO.StreamWriter($s);$w.WriteLine('sendkey l');$w.Flush();Start-Sleep -Milliseconds 100;$w.Close();$s.Close();$c.Close()"
echo sendkey p | powershell -c "$c=New-Object Net.Sockets.TcpClient('127.0.0.1',4444);$s=$c.GetStream();$w=New-Object IO.StreamWriter($s);$w.WriteLine('sendkey p');$w.Flush();Start-Sleep -Milliseconds 100;$w.Close();$s.Close();$c.Close()"
echo sendkey ret | powershell -c "$c=New-Object Net.Sockets.TcpClient('127.0.0.1',4444);$s=$c.GetStream();$w=New-Object IO.StreamWriter($s);$w.WriteLine('sendkey ret');$w.Flush();Start-Sleep -Milliseconds 100;$w.Close();$s.Close();$c.Close()"
timeout /t 1 >nul

REM Screenshot after help
echo Taking help screenshot...
powershell -c "$c=New-Object Net.Sockets.TcpClient('127.0.0.1',4444);$s=$c.GetStream();$w=New-Object IO.StreamWriter($s);$w.WriteLine('screendump E:\vmtest\kerneltest1\help_key.ppm');$w.Flush();Start-Sleep -Milliseconds 500;$w.Close();$s.Close();$c.Close()"

REM Send "ls" keys
echo Sending ls...
echo sendkey l | powershell -c "$c=New-Object Net.Sockets.TcpClient('127.0.0.1',4444);$s=$c.GetStream();$w=New-Object IO.StreamWriter($s);$w.WriteLine('sendkey l');$w.Flush();Start-Sleep -Milliseconds 100;$w.Close();$s.Close();$c.Close()"
echo sendkey s | powershell -c "$c=New-Object Net.Sockets.TcpClient('127.0.0.1',4444);$s=$c.GetStream();$w=New-Object IO.StreamWriter($s);$w.WriteLine('sendkey s');$w.Flush();Start-Sleep -Milliseconds 100;$w.Close();$s.Close();$c.Close()"
echo sendkey ret | powershell -c "$c=New-Object Net.Sockets.TcpClient('127.0.0.1',4444);$s=$c.GetStream();$w=New-Object IO.StreamWriter($s);$w.WriteLine('sendkey ret');$w.Flush();Start-Sleep -Milliseconds 100;$w.Close();$s.Close();$c.Close()"
timeout /t 1 >nul

REM Screenshot after ls
echo Taking ls screenshot...
powershell -c "$c=New-Object Net.Sockets.TcpClient('127.0.0.1',4444);$s=$c.GetStream();$w=New-Object IO.StreamWriter($s);$w.WriteLine('screendump E:\vmtest\kerneltest1\ls_key.ppm');$w.Flush();Start-Sleep -Milliseconds 500;$w.Close();$s.Close();$c.Close()"

REM Convert
python -c "from PIL import Image; Image.open('E:/vmtest/kerneltest1/help_key.ppm').save('E:/vmtest/kerneltest1/help_key.png'); Image.open('E:/vmtest/kerneltest1/ls_key.ppm').save('E:/vmtest/kerneltest1/ls_cmd.png'); print('Done')"

echo Done!
pause
