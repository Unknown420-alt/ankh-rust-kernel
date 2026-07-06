import struct, sys

fname = sys.argv[1] if len(sys.argv) > 1 else r"D:\kerneltest1\nic_dump7.pcap"
with open(fname, "rb") as f:
    f.read(24)  # skip global header
    i = 0
    while True:
        hdr = f.read(16)
        if len(hdr) < 16: break
        ts_sec, ts_usec, incl_len, orig_len = struct.unpack("<IIII", hdr)
        data = f.read(incl_len)
        if len(data) < 14: break
        i += 1
        dst = ':'.join(f'{b:02X}' for b in data[0:6])
        src = ':'.join(f'{b:02X}' for b in data[6:12])
        etype = (data[12] << 8) | data[13]
        if etype == 0x0800 and len(data) >= 54:
            ip = data[14:34]
            proto = ip[9]
            src_ip = '.'.join(str(b) for b in ip[12:16])
            dst_ip = '.'.join(str(b) for b in ip[16:20])
            if proto == 6 and len(data) >= 34:
                tcp = data[34:34+min(20, len(data)-34)]
                flags = tcp[13] if len(tcp) > 13 else 0
                syn = bool(flags & 0x02)
                ack = bool(flags & 0x10)
                psh = bool(flags & 0x08)
                fstr = '+'.join(f for f,b in [('SYN',syn),('ACK',ack),('PSH',psh)] if b)
                payload = data[34+20:] if len(data) > 54 else b''
                pdata = payload[:20].hex() if payload else ''
                print(f"#{i:2d} TCP [{fstr}] {orig_len}B {src_ip} -> {dst_ip} payload={len(payload)} {pdata}")
            else:
                print(f"#{i:2d} IP proto={proto} {orig_len}B {src_ip} -> {dst_ip}")
        elif etype == 0x0806:
            print(f"#{i:2d} ARP ({orig_len}B)")
        else:
            print(f"#{i:2d} 0x{etype:04X} ({orig_len}B)")
