import struct

with open(r"D:\kerneltest1\nic_tcp.pcap", "rb") as f:
    f.read(24)
    i = 0
    while True:
        hdr = f.read(16)
        if len(hdr) < 16: break
        ts, ts_us, incl, orig = struct.unpack("<IIII", hdr)
        if incl == 0 or incl > 50000: break
        data = f.read(incl)
        if len(data) < 14: break
        i += 1
        etype = (data[12] << 8) | data[13]
        if etype == 0x0806:
            print(f"#{i:2d} ARP {orig}B")
        elif etype == 0x0800 and len(data) >= 54:
            ip = data[14:34]
            proto = ip[9]
            src = '.'.join(str(b) for b in ip[12:16])
            dst = '.'.join(str(b) for b in ip[16:20])
            if proto == 6 and len(data) >= 54:
                tcp = data[34:54]
                flags = tcp[13]
                syn = bool(flags & 0x02)
                ack = bool(flags & 0x10)
                psh = bool(flags & 0x08)
                fstr = '+'.join(f for f,b in [('SYN',syn),('ACK',ack),('PSH',psh)] if b)
                payload_len = max(0, orig - 54)
                print(f"#{i:2d} TCP [{fstr}] {orig}B {src}->{dst} payload={payload_len}")
            else:
                print(f"#{i:2d} IP p={proto} {orig}B {src}->{dst}")
        else:
            print(f"#{i:2d} 0x{etype:04X} {orig}B")
