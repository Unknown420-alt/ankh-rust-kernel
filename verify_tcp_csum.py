import struct

fname = r"D:\kerneltest1\nic_dump7.pcap"
with open(fname, "rb") as f:
    f.read(24)

for i in range(20):
    hdr = f.read(16)
    if len(hdr) < 16: break
    _, _, incl_len, orig_len = struct.unpack("<IIII", hdr)
    data = f.read(incl_len)
    if len(data) < 14: break

    etype = (data[12] << 8) | data[13]
    if etype != 0x0800 or len(data) < 54: continue

    ip = data[14:34]
    proto = ip[9]
    if proto != 6 or len(data) < 54: continue

    tcp = data[34:54]
    sport = (tcp[0] << 8) | tcp[1]
    dport = (tcp[2] << 8) | tcp[3]
    seq = (tcp[4] << 24) | (tcp[5] << 16) | (tcp[6] << 8) | tcp[7]
    ack = (tcp[8] << 24) | (tcp[9] << 16) | (tcp[10] << 8) | tcp[11]
    flags = tcp[13]
    doff = (tcp[12] >> 4) & 0x0F
    tcp_hdr_len = doff * 4
    tcp_total_len = orig_len - 14 - 20
    tcp_csum_stored = (tcp[16] << 8) | tcp[17]

    # Verify TCP checksum
    src_ip = bytes(ip[12:16])
    dst_ip = bytes(ip[16:20])
    csum = 0
    csum += (src_ip[0] << 8) | src_ip[1]
    csum += (src_ip[2] << 8) | src_ip[3]
    csum += (dst_ip[0] << 8) | dst_ip[1]
    csum += (dst_ip[2] << 8) | dst_ip[3]
    csum += 6  # proto
    csum += tcp_total_len
    for j in range(0, tcp_total_len, 2):
        b1 = data[34+j] if j < len(data)-34 else 0
        b2 = data[34+j+1] if j+1 < len(data)-34 else 0
        csum += (b1 << 8) | b2
    while csum >> 16:
        csum = (csum & 0xFFFF) + (csum >> 16)
    csum_computed = (~csum) & 0xFFFF

    flag_names = []
    if flags & 0x02: flag_names.append("SYN")
    if flags & 0x10: flag_names.append("ACK")
    if flags & 0x08: flag_names.append("PSH")
    flags_str = "+".join(flag_names)

    print(f"#{i+1} TCP [{flags_str}] {sport}->{dport} seq={seq:#010x} ack={ack:#010x}")
    print(f"   tcp_len={tcp_total_len} hdr_len={tcp_hdr_len} stored_csum={tcp_csum_stored:#06x} computed={csum_computed:#06x} match={tcp_csum_stored==csum_computed}")
