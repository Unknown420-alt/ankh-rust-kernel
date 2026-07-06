import struct, sys

fname = sys.argv[1] if len(sys.argv) > 1 else r"D:\kerneltest1\nic_dump2.pcap"
with open(fname, "rb") as f:
    magic, ver_maj, ver_min, tz, sigfigs, snaplen, network = struct.unpack("<IHHiIII", f.read(24))
    print(f"PCAP: {fname} magic=0x{magic:08X}")
    for i in range(20):
        hdr = f.read(16)
        if len(hdr) < 16: break
        ts_sec, ts_usec, incl_len, orig_len = struct.unpack("<IIII", hdr)
        data = f.read(incl_len)
        if len(data) < 14: break
        dst_mac = ':'.join(f'{b:02X}' for b in data[0:6])
        src_mac = ':'.join(f'{b:02X}' for b in data[6:12])
        etype = (data[12] << 8) | data[13]
        if etype == 0x0806 and len(data) >= 42:
            arp_op = (data[20] << 8) | data[21]
            arp_sender = ':'.join(f'{b:02X}' for b in data[22:28])
            arp_sip = '.'.join(str(b) for b in data[28:32])
            arp_tip = '.'.join(str(b) for b in data[38:42])
            op_name = "REQ" if arp_op == 1 else "REPLY" if arp_op == 2 else f"?{arp_op}"
            print(f"  #{i+1} ARP {op_name} ({orig_len}B) dst={dst_mac} src={src_mac} sender={arp_sip} target={arp_tip}")
        elif etype == 0x0800:
            print(f"  #{i+1} IP ({orig_len}B) dst={dst_mac} src={src_mac}")
        else:
            print(f"  #{i+1} 0x{etype:04X} ({orig_len}B) dst={dst_mac} src={src_mac}")
