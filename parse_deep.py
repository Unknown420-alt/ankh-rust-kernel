import struct

fname = r"D:\kerneltest1\nic_dump7.pcap"
with open(fname, "rb") as f:
    magic = struct.unpack("<I", f.read(4))[0]
    f.read(20)  # skip rest of header
    
    for i in range(10):
        hdr = f.read(16)
        if len(hdr) < 16: break
        ts_sec, ts_usec, incl_len, orig_len = struct.unpack("<IIII", hdr)
        data = f.read(incl_len)
        if len(data) < 14: break
        
        dst = ':'.join(f'{b:02X}' for b in data[0:6])
        src = ':'.join(f'{b:02X}' for b in data[6:12])
        etype = (data[12] << 8) | data[13]
        
        if etype == 0x0800 and len(data) >= 54:
            # IP + TCP
            ip = data[14:34]
            ver_ihl = ip[0]
            ihl = (ver_ihl & 0x0F) * 4
            ip_len = (ip[2] << 8) | ip[3]
            proto = ip[9]
            ip_csum = (ip[10] << 8) | ip[11]
            src_ip = '.'.join(str(b) for b in ip[12:16])
            dst_ip = '.'.join(str(b) for b in ip[16:20])
            
            if proto == 6 and len(data) >= 34 + 20:
                tcp = data[34:34+20]
                sport = (tcp[0] << 8) | tcp[1]
                dport = (tcp[2] << 8) | tcp[3]
                seq = (tcp[4] << 24) | (tcp[5] << 16) | (tcp[6] << 8) | tcp[7]
                ack = (tcp[8] << 24) | (tcp[9] << 16) | (tcp[10] << 8) | tcp[11]
                flags = tcp[13]
                syn = bool(flags & 0x02)
                ack_f = bool(flags & 0x10)
                tcp_csum = (tcp[16] << 8) | tcp[17]
                
                flag_str = []
                if syn: flag_str.append("SYN")
                if ack_f: flag_str.append("ACK")
                
                print(f"  #{i+1} TCP [{'+'.join(flag_str)}] {orig_len}B")
                print(f"       {src_ip}:{sport} -> {dst_ip}:{dport}")
                print(f"       seq={seq:#010x} ack={ack:#010x} flags=0x{flags:02x}")
                print(f"       ip_csum=0x{ip_csum:04x} tcp_csum=0x{tcp_csum:04x}")
                
                # Verify IP checksum
                ip_sum = 0
                for j in range(0, 20, 2):
                    ip_sum += (ip[j] << 8) | ip[j+1]
                while ip_sum >> 16:
                    ip_sum = (ip_sum & 0xFFFF) + (ip_sum >> 16)
                ip_ok = ((~ip_sum) & 0xFFFF) == 0
                print(f"       IP checksum valid: {ip_ok}")
            elif etype == 0x0806:
                print(f"  #{i+1} ARP ({orig_len}B)")
            else:
                print(f"  #{i+1} 0x{etype:04X} ({orig_len}B)")
