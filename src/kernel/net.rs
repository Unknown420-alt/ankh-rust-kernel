//! Network Stack for ANKH Kernel
//! Includes Loopback and basic Ethernet drivers

#[derive(Debug, Clone, Copy)]
pub struct IpAddress(pub [u8; 4]);

impl IpAddress {
    pub const fn new(a: u8, b: u8, c: u8, d: u8) -> Self {
        IpAddress([a, b, c, d])
    }

    pub const fn loopback() -> Self {
        IpAddress([127, 0, 0, 1])
    }

    pub const fn broadcast() -> Self {
        IpAddress([255, 255, 255, 255])
    }

    pub const fn zero() -> Self {
        IpAddress([0, 0, 0, 0])
    }

    pub fn as_u32(&self) -> u32 {
        (self.0[0] as u32)
            | (self.0[1] as u32) << 8
            | (self.0[2] as u32) << 16
            | (self.0[3] as u32) << 24
    }

    pub fn from_u32(val: u32) -> Self {
        IpAddress([
            (val & 0xFF) as u8,
            ((val >> 8) & 0xFF) as u8,
            ((val >> 16) & 0xFF) as u8,
            ((val >> 24) & 0xFF) as u8,
        ])
    }

    pub fn to_string(&self) -> &'static str {
        static mut BUF: [u8; 16] = [0u8; 16];
        unsafe {
            let mut i = 0;
            let mut p = 0;
            while i < 4 {
                let mut n = self.0[i];
                let mut digits = [0u8; 4];
                let mut d = 0;
                if n == 0 {
                    digits[0] = b'0';
                    d = 1;
                } else {
                    while n > 0 {
                        digits[d] = b'0' + (n % 10);
                        n /= 10;
                        d += 1;
                    }
                }
                for j in (0..d).rev() {
                    BUF[p] = digits[j];
                    p += 1;
                }
                if i < 3 {
                    BUF[p] = b'.';
                    p += 1;
                }
                i += 1;
            }
            BUF[p] = 0;
            core::str::from_utf8_unchecked(&BUF[..p])
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub struct MacAddress(pub [u8; 6]);

impl MacAddress {
    pub const fn zero() -> Self {
        MacAddress([0, 0, 0, 0, 0, 0])
    }

    pub const fn loopback() -> Self {
        MacAddress([0, 0, 0, 0, 0, 1])
    }

    pub fn as_u48(&self) -> u64 {
        (self.0[0] as u64)
            | (self.0[1] as u64) << 8
            | (self.0[2] as u64) << 16
            | (self.0[3] as u64) << 24
            | (self.0[4] as u64) << 32
            | (self.0[5] as u64) << 40
    }
}

pub mod eth {
    use super::*;

    #[repr(C, packed)]
    pub struct Frame {
        pub dst: [u8; 6],
        pub src: [u8; 6],
        pub ether_type: u16,
    }

    pub const ETH_IPV4: u16 = 0x0800;
    pub const ETH_ARP: u16 = 0x0806;
    pub const ETH_IPV6: u16 = 0x86DD;
    pub const ETH_ETHERNET: u16 = 0x6558;

    impl Frame {
        pub fn new(src: MacAddress, dst: MacAddress, ether_type: u16) -> Self {
            let mut f = Frame {
                dst: [0; 6],
                src: [0; 6],
                ether_type: ether_type.to_be(),
            };
            f.dst.copy_from_slice(&dst.0);
            f.src.copy_from_slice(&src.0);
            f
        }
    }
}

pub mod ipv4 {
    use super::*;

    #[repr(C, packed)]
    pub struct Header {
        pub ver_ihl: u8,
        pub tos: u8,
        pub len: u16,
        pub id: u16,
        pub flags_frag: u16,
        pub ttl: u8,
        pub proto: u8,
        pub checksum: u16,
        pub src: [u8; 4],
        pub dst: [u8; 4],
    }

    pub const PROTO_ICMP: u8 = 1;
    pub const PROTO_TCP: u8 = 6;
    pub const PROTO_UDP: u8 = 17;

    impl Header {
        pub fn new(src: IpAddress, dst: IpAddress, proto: u8, len: u16) -> Self {
            let mut hdr = Header {
                ver_ihl: 0x45,
                tos: 0,
                len: len.to_be(),
                id: 0,
                flags_frag: 0,
                ttl: 64,
                proto,
                checksum: 0,
                src: src.0,
                dst: dst.0,
            };
            // Compute IP header checksum (20 bytes, 10 x 16-bit words)
            let raw = unsafe {
                core::slice::from_raw_parts(&hdr as *const Self as *const u8, 20)
            };
            let mut sum: u32 = 0;
            for i in (0..20).step_by(2) {
                sum += ((raw[i] as u32) << 8) | (raw[i + 1] as u32);
            }
            while sum >> 16 != 0 {
                sum = (sum & 0xFFFF) + (sum >> 16);
            }
            hdr.checksum = (!sum as u16).to_be();
            hdr
        }
    }
}

pub mod tcp {
    use super::*;

    #[repr(C, packed)]
    pub struct Header {
        pub src_port: u16,
        pub dst_port: u16,
        pub seq: u32,
        pub ack: u32,
        pub doff_flags: u16,
        pub window: u16,
        pub checksum: u16,
        pub urgent: u16,
    }

    pub const FLAG_FIN: u16 = 0x0001;
    pub const FLAG_SYN: u16 = 0x0002;
    pub const FLAG_RST: u16 = 0x0004;
    pub const FLAG_PSH: u16 = 0x0008;
    pub const FLAG_ACK: u16 = 0x0010;
    pub const FLAG_URG: u16 = 0x0020;
    pub const FLAG_ECE: u16 = 0x0040;
    pub const FLAG_CWR: u16 = 0x0080;
    pub const FLAG_NS:  u16 = 0x0100;

    impl Header {
        pub fn new(src_port: u16, dst_port: u16, seq: u32, ack: u32) -> Self {
            Header {
                src_port: src_port.to_be(),
                dst_port: dst_port.to_be(),
                seq: seq.to_be(),
                ack: ack.to_be(),
                doff_flags: (0x5000u16).to_be(),
                window: 65535u16.to_be(),
                checksum: 0,
                urgent: 0,
            }
        }

        /// Extract raw 16-bit doff_flags value in host byte order
        pub fn raw_flags(&self) -> u16 {
            u16::from_be(self.doff_flags)
        }

        /// Get TCP data offset (header length in 32-bit words, min 5)
        pub fn data_offset(&self) -> u8 {
            ((u16::from_be(self.doff_flags) >> 12) & 0x0F) as u8
        }

        /// Get TCP flags (lower 9 bits of doff_flags)
        pub fn flags(&self) -> u16 {
            u16::from_be(self.doff_flags) & 0x01FF
        }

        /// Check if a specific flag is set
        pub fn has_flag(&self, flag: u16) -> bool {
            (self.flags() & flag) != 0
        }

        /// Set TCP flags while preserving data offset
        pub fn set_flags(&mut self, flags: u16) {
            let raw = u16::from_be(self.doff_flags);
            let doff = raw & 0xF000;
            self.doff_flags = (doff | (flags & 0x01FF)).to_be();
        }

        /// Set data offset while preserving flags
        pub fn set_data_offset(&mut self, doff: u8) {
            let raw = u16::from_be(self.doff_flags);
            let flags = raw & 0x01FF;
            self.doff_flags = (((doff as u16) << 12) | flags).to_be();
        }
    }
}

/// TCP state machine states
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum TcpState {
    Closed,
    Listen,
    SynSent,
    SynReceived,
    Established,
    FinWait1,
    FinWait2,
    CloseWait,
    Closing,
    LastAck,
    TimeWait,
}

impl TcpState {
    pub fn is_connected(&self) -> bool {
        matches!(self, TcpState::Established)
    }

    pub fn is_closed(&self) -> bool {
        matches!(self, TcpState::Closed)
    }

    pub fn is_closing(&self) -> bool {
        matches!(
            self,
            TcpState::FinWait1
                | TcpState::FinWait2
                | TcpState::CloseWait
                | TcpState::Closing
                | TcpState::LastAck
                | TcpState::TimeWait
        )
    }
}

/// TCP events that trigger state transitions
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum TcpEvent {
    ActiveOpen,
    PassiveOpen,
    SendSyn,
    ReceiveSyn,
    ReceiveSynAck,
    SendAck,
    ReceiveAck,
    SendFin,
    ReceiveFin,
    Close,
    Timeout,
}

/// TCP control block — per-connection state
#[derive(Debug, Clone, Copy)]
pub struct TcpControlBlock {
    pub state: TcpState,
    pub src_port: u16,
    pub dst_port: u16,
    pub seq: u32,
    pub ack: u32,
    pub src_ip: IpAddress,
    pub dst_ip: IpAddress,
}

impl TcpControlBlock {
    pub fn new() -> Self {
        TcpControlBlock {
            state: TcpState::Closed,
            src_port: 0,
            dst_port: 0,
            seq: 0,
            ack: 0,
            src_ip: IpAddress::zero(),
            dst_ip: IpAddress::zero(),
        }
    }

    pub fn with_ports(mut self, src_port: u16, dst_port: u16) -> Self {
        self.src_port = src_port;
        self.dst_port = dst_port;
        self
    }

    pub fn with_ip(mut self, src: IpAddress, dst: IpAddress) -> Self {
        self.src_ip = src;
        self.dst_ip = dst;
        self
    }

    /// Apply a TCP event and try to transition state.
    /// Returns true on valid transition, false if illegal.
    pub fn on_event(&mut self, event: TcpEvent) -> bool {
        match (self.state, event) {
            // CLOSED → SYN_SENT (active open)
            (TcpState::Closed, TcpEvent::ActiveOpen) => {
                self.state = TcpState::SynSent;
                // Generate initial SEQ
                self.seq = 1;
                self.ack = 0;
                true
            }
            // CLOSED → LISTEN (passive open)
            (TcpState::Closed, TcpEvent::PassiveOpen) => {
                self.state = TcpState::Listen;
                true
            }
            // LISTEN → SYN_RECEIVED (got SYN while listening)
            (TcpState::Listen, TcpEvent::ReceiveSyn) => {
                self.state = TcpState::SynReceived;
                self.ack = self.seq.wrapping_add(1);
                self.seq = 1;
                true
            }
            // SYN_SENT → ESTABLISHED (got SYN+ACK)
            (TcpState::SynSent, TcpEvent::ReceiveSynAck) => {
                self.state = TcpState::Established;
                self.ack = self.ack.wrapping_add(1);
                true
            }
            // SYN_SENT → SYN_RECEIVED (simultaneous open)
            (TcpState::SynSent, TcpEvent::ReceiveSyn) => {
                self.state = TcpState::SynReceived;
                true
            }
            // SYN_RECEIVED → ESTABLISHED (got ACK)
            (TcpState::SynReceived, TcpEvent::ReceiveAck) => {
                self.state = TcpState::Established;
                true
            }
            // ESTABLISHED → FIN_WAIT1 (active close)
            (TcpState::Established, TcpEvent::Close) => {
                self.state = TcpState::FinWait1;
                true
            }
            // ESTABLISHED → CLOSE_WAIT (got FIN)
            (TcpState::Established, TcpEvent::ReceiveFin) => {
                self.state = TcpState::CloseWait;
                true
            }
            // FIN_WAIT1 → CLOSING (got FIN, awaiting ACK)
            (TcpState::FinWait1, TcpEvent::ReceiveFin) => {
                self.state = TcpState::Closing;
                true
            }
            // FIN_WAIT1 → TIME_WAIT (got FIN+ACK)
            (TcpState::FinWait1, TcpEvent::ReceiveSynAck) => {
                self.state = TcpState::TimeWait;
                true
            }
            // FIN_WAIT1 → FIN_WAIT2 (got ACK, waiting for FIN)
            (TcpState::FinWait1, TcpEvent::ReceiveAck) => {
                self.state = TcpState::FinWait2;
                true
            }
            // FIN_WAIT2 → TIME_WAIT (got FIN)
            (TcpState::FinWait2, TcpEvent::ReceiveFin) => {
                self.state = TcpState::TimeWait;
                true
            }
            // CLOSE_WAIT → LAST_ACK (close after passive close)
            (TcpState::CloseWait, TcpEvent::Close) => {
                self.state = TcpState::LastAck;
                true
            }
            // CLOSING → TIME_WAIT (got ACK)
            (TcpState::Closing, TcpEvent::ReceiveAck) => {
                self.state = TcpState::TimeWait;
                true
            }
            // LAST_ACK → CLOSED (got ACK)
            (TcpState::LastAck, TcpEvent::ReceiveAck) => {
                self.state = TcpState::Closed;
                true
            }
            // TIME_WAIT → CLOSED (timeout)
            (TcpState::TimeWait, TcpEvent::Timeout) => {
                self.state = TcpState::Closed;
                true
            }
            _ => false,
        }
    }

    /// Return the TCP header flags to send in the current state
    pub fn output_flags(&self) -> u16 {
        match self.state {
            TcpState::SynSent => tcp::FLAG_SYN,
            TcpState::SynReceived => tcp::FLAG_SYN | tcp::FLAG_ACK,
            TcpState::Established => tcp::FLAG_ACK,
            TcpState::FinWait1 => tcp::FLAG_FIN | tcp::FLAG_ACK,
            TcpState::FinWait2 => tcp::FLAG_ACK,
            TcpState::CloseWait => tcp::FLAG_ACK,
            TcpState::Closing => tcp::FLAG_FIN | tcp::FLAG_ACK,
            TcpState::LastAck => tcp::FLAG_FIN | tcp::FLAG_ACK,
            _ => 0,
        }
    }
}

pub mod udp {
    use super::*;

    #[repr(C, packed)]
    pub struct Header {
        pub src_port: u16,
        pub dst_port: u16,
        pub length: u16,
        pub checksum: u16,
    }

    impl Header {
        pub fn new(src_port: u16, dst_port: u16, len: u16) -> Self {
            Header {
                src_port: src_port.to_be(),
                dst_port: dst_port.to_be(),
                length: len.to_be(),
                checksum: 0,
            }
        }
    }
}

pub mod icmp {
    use super::*;

    #[repr(C, packed)]
    pub struct Header {
        pub type_code: u8,
        pub code: u8,
        pub checksum: u16,
        pub identifier: u16,
        pub sequence: u16,
    }

    pub const ECHO_REPLY: u8 = 0;
    pub const ECHO_REQUEST: u8 = 8;

    impl Header {
        pub fn new_echo_request(id: u16, seq: u16) -> Self {
            let mut h = Header {
                type_code: ECHO_REQUEST,
                code: 0,
                checksum: 0,
                identifier: id.to_be(),
                sequence: seq.to_be(),
            };
            // Calculate checksum over the header (8 bytes)
            let raw = unsafe {
                core::slice::from_raw_parts(&h as *const Self as *const u8, 8)
            };
            h.checksum = checksum16(raw).to_be();
            h
        }

        pub fn new_echo_reply(id: u16, seq: u16) -> Self {
            let mut h = Header {
                type_code: ECHO_REPLY,
                code: 0,
                checksum: 0,
                identifier: id.to_be(),
                sequence: seq.to_be(),
            };
            let raw = unsafe {
                core::slice::from_raw_parts(&h as *const Self as *const u8, 8)
            };
            h.checksum = checksum16(raw).to_be();
            h
        }
    }
}

/// Internet checksum (RFC 1071) for 16-bit words
pub fn checksum16(data: &[u8]) -> u16 {
    let mut sum: u32 = 0;
    let mut i = 0;
    while i + 1 < data.len() {
        sum += ((data[i] as u32) << 8) | (data[i + 1] as u32);
        i += 2;
    }
    if i < data.len() {
        sum += (data[i] as u32) << 8;
    }
    while sum >> 16 != 0 {
        sum = (sum & 0xFFFF) + (sum >> 16);
    }
    !sum as u16
}

/// Build and send an ICMP echo request (ping) to the target IP
pub fn ping_send(target: IpAddress, id: u16, seq: u16) -> bool {
    let src_ip = get_ip();
    let src_mac = get_mac();
    let dst_mac = match arp::resolve(target) {
        Some(m) => m,
        None => return false,
    };

    let icmp_hdr = icmp::Header::new_echo_request(id, seq);
    let ip_hdr = ipv4::Header::new(src_ip, target, ipv4::PROTO_ICMP, 8);
    let eth_hdr = eth::Frame::new(src_mac, dst_mac, eth::ETH_IPV4);

    // Assemble packet: ethernet + IPv4 + ICMP
    let mut packet = [0u8; 14 + 20 + 8];
    let eth_bytes = unsafe {
        core::slice::from_raw_parts(&eth_hdr as *const _ as *const u8, 14)
    };
    let ip_bytes = unsafe {
        core::slice::from_raw_parts(&ip_hdr as *const _ as *const u8, 20)
    };
    let icmp_bytes = unsafe {
        core::slice::from_raw_parts(&icmp_hdr as *const _ as *const u8, 8)
    };
    packet[..14].copy_from_slice(eth_bytes);
    packet[14..34].copy_from_slice(ip_bytes);
    packet[34..42].copy_from_slice(icmp_bytes);

    send(&packet)
}

/// Process an incoming ICMP echo request and send a reply
pub fn handle_icmp_echo(data: &[u8]) -> Option<[u8; 42]> {
    if data.len() < 8 {
        return None;
    }
    let id = u16::from_be_bytes([data[4], data[5]]);
    let seq = u16::from_be_bytes([data[6], data[7]]);

    let src_ip = get_ip();
    let dst_ip = IpAddress::from_u32(u32::from_be_bytes([data[0], data[1], data[2], data[3]]));
    // Actually, the caller should pass src/dst IPs separately
    // For now, construct reply using our IP as src

    let icmp_reply = icmp::Header::new_echo_reply(id, seq);
    let ip_hdr = ipv4::Header::new(src_ip, dst_ip, ipv4::PROTO_ICMP, 8);
    let eth_hdr = eth::Frame::new(get_mac(), arp::resolve(dst_ip).unwrap_or(MacAddress::loopback()), eth::ETH_IPV4);

    let mut reply = [0u8; 42];
    let eth_bytes = unsafe {
        core::slice::from_raw_parts(&eth_hdr as *const _ as *const u8, 14)
    };
    let ip_bytes = unsafe {
        core::slice::from_raw_parts(&ip_hdr as *const _ as *const u8, 20)
    };
    let icmp_bytes = unsafe {
        core::slice::from_raw_parts(&icmp_reply as *const _ as *const u8, 8)
    };
    reply[..14].copy_from_slice(eth_bytes);
    reply[14..34].copy_from_slice(ip_bytes);
    reply[34..42].copy_from_slice(icmp_bytes);
    Some(reply)
}

pub mod arp {
    use super::*;

    #[repr(C, packed)]
    pub struct Packet {
        pub htype: u16,       // Hardware type (1 = Ethernet)
        pub ptype: u16,       // Protocol type (0x0800 = IPv4)
        pub hlen: u8,         // Hardware address length (6)
        pub plen: u8,         // Protocol address length (4)
        pub oper: u16,        // Operation (1 = request, 2 = reply)
        pub sha: [u8; 6],     // Sender hardware address
        pub spa: [u8; 4],     // Sender protocol address
        pub tha: [u8; 6],     // Target hardware address
        pub tpa: [u8; 4],     // Target protocol address
    }

    pub const ARP_REQUEST: u16 = 1;
    pub const ARP_REPLY: u16 = 2;
    pub const HTYPE_ETHERNET: u16 = 1;

    impl Packet {
        pub fn new_request(src_mac: MacAddress, src_ip: IpAddress, target_ip: IpAddress) -> Self {
            Packet {
                htype: HTYPE_ETHERNET.to_be(),
                ptype: eth::ETH_IPV4.to_be(),
                hlen: 6,
                plen: 4,
                oper: ARP_REQUEST.to_be(),
                sha: src_mac.0,
                spa: src_ip.0,
                tha: [0; 6],
                tpa: target_ip.0,
            }
        }

        pub fn new_reply(
            src_mac: MacAddress,
            src_ip: IpAddress,
            dst_mac: MacAddress,
            dst_ip: IpAddress,
        ) -> Self {
            Packet {
                htype: HTYPE_ETHERNET.to_be(),
                ptype: eth::ETH_IPV4.to_be(),
                hlen: 6,
                plen: 4,
                oper: ARP_REPLY.to_be(),
                sha: src_mac.0,
                spa: src_ip.0,
                tha: dst_mac.0,
                tpa: dst_ip.0,
            }
        }

        pub fn is_request(&self) -> bool {
            u16::from_be(self.oper) == ARP_REQUEST
        }

        pub fn is_reply(&self) -> bool {
            u16::from_be(self.oper) == ARP_REPLY
        }

        pub fn sender_ip(&self) -> IpAddress {
            IpAddress(self.spa)
        }

        pub fn target_ip(&self) -> IpAddress {
            IpAddress(self.tpa)
        }

        pub fn sender_mac(&self) -> MacAddress {
            MacAddress(self.sha)
        }

        pub fn target_mac(&self) -> MacAddress {
            MacAddress(self.tha)
        }
    }

    const CACHE_SIZE: usize = 16;

    #[derive(Debug, Clone, Copy)]
    pub struct CacheEntry {
        pub ip: IpAddress,
        pub mac: MacAddress,
        pub valid: bool,
    }

    impl CacheEntry {
        pub const fn empty() -> Self {
            CacheEntry {
                ip: IpAddress::zero(),
                mac: MacAddress::zero(),
                valid: false,
            }
        }
    }

    pub struct ArpCache {
        pub entries: [CacheEntry; CACHE_SIZE],
        pub count: usize,
    }

    impl ArpCache {
        pub const fn new() -> Self {
            ArpCache {
                entries: [CacheEntry::empty(); CACHE_SIZE],
                count: 0,
            }
        }

        pub fn lookup(&self, ip: &IpAddress) -> Option<MacAddress> {
            for i in 0..self.count {
                if self.entries[i].valid && self.entries[i].ip.0 == ip.0 {
                    return Some(self.entries[i].mac);
                }
            }
            None
        }

        pub fn update(&mut self, ip: IpAddress, mac: MacAddress) {
            for i in 0..self.count {
                if self.entries[i].ip.0 == ip.0 {
                    self.entries[i].mac = mac;
                    self.entries[i].valid = true;
                    return;
                }
            }
            if self.count < CACHE_SIZE {
                self.entries[self.count] = CacheEntry { ip, mac, valid: true };
                self.count += 1;
            }
        }

        pub fn remove(&mut self, ip: &IpAddress) {
            for i in 0..self.count {
                if self.entries[i].ip.0 == ip.0 {
                    self.entries[i].valid = false;
                }
            }
        }
    }

    pub static mut ARP_CACHE: ArpCache = ArpCache::new();

    /// Send an ARP request for the given IP and return the response MAC
    pub fn resolve(ip: IpAddress) -> Option<MacAddress> {
        // Check cache first
        unsafe {
            if let Some(mac) = ARP_CACHE.lookup(&ip) {
                return Some(mac);
            }
        }

        let my_ip = super::get_ip();
        let my_mac = super::get_mac();

        // For loopback or same-subnet, resolve locally
        if ip.0[0] == 127 || ip.0 == my_ip.0 {
            let mac = MacAddress::loopback();
            unsafe { ARP_CACHE.update(ip, mac); }
            return Some(mac);
        }

        // Build and send ARP request
        let arp = Packet::new_request(my_mac, my_ip, ip);
        let arp_bytes = unsafe {
            core::slice::from_raw_parts(&arp as *const Packet as *const u8, core::mem::size_of::<Packet>())
        };

        // Build Ethernet frame for ARP
        let eth_hdr = super::eth::Frame::new(
            my_mac,
            MacAddress([0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF]),
            super::eth::ETH_ARP,
        );
        let mut frame = [0u8; 14 + 28];
        let eth_bytes = unsafe {
            core::slice::from_raw_parts(&eth_hdr as *const _ as *const u8, 14)
        };
        frame[..14].copy_from_slice(eth_bytes);
        frame[14..42].copy_from_slice(arp_bytes);

        // Send and poll for reply (up to 5 attempts)
        for _ in 0..5 {
            super::send(&frame);

            let mut recv_buf = [0u8; 1500];
            if let Some(n) = super::recv(&mut recv_buf) {
                if n >= 42 {
                    let ether_type = ((recv_buf[12] as u16) << 8) | (recv_buf[13] as u16);
                    if ether_type == super::eth::ETH_ARP && n >= 42 {
                        let reply = unsafe {
                            &*((recv_buf[14..].as_ptr()) as *const Packet)
                        };
                        if reply.is_reply() && reply.target_ip().0 == my_ip.0
                            && reply.sender_ip().0 == ip.0
                        {
                            let mac = reply.sender_mac();
                            unsafe { ARP_CACHE.update(ip, mac); }
                            return Some(mac);
                        }
                    }
                }
            }
        }

        // Fallback for unreachable hosts on loopback
        if ip.0[0] == 127 {
            let mac = MacAddress::loopback();
            unsafe { ARP_CACHE.update(ip, mac); }
            return Some(mac);
        }

        None
    }

    /// Handle an incoming ARP packet
    pub fn handle(packet: &Packet, nic_mac: MacAddress, nic_ip: IpAddress) -> Option<Packet> {
        if packet.is_request() {
            // Check if target IP matches our IP
            if packet.target_ip().0 == nic_ip.0 {
                // Update cache with sender info
                unsafe {
                    ARP_CACHE.update(packet.sender_ip(), packet.sender_mac());
                }
                // Send ARP reply
                Some(Packet::new_reply(
                    nic_mac,
                    nic_ip,
                    packet.sender_mac(),
                    packet.sender_ip(),
                ))
            } else {
                None
            }
        } else if packet.is_reply() {
            // Update cache with resolved address
            unsafe {
                ARP_CACHE.update(packet.sender_ip(), packet.sender_mac());
            }
            None
        } else {
            None
        }
    }
}

const LOOPBACK_MTU: usize = 65536;

pub struct LoopbackDevice {
    pub ip: IpAddress,
    pub netmask: IpAddress,
    pub mac: MacAddress,
    pub mtu: usize,
    rx_buffer: [u8; LOOPBACK_MTU],
    rx_len: usize,
    tx_buffer: [u8; LOOPBACK_MTU],
    tx_len: usize,
}

impl LoopbackDevice {
    pub const fn new() -> Self {
        LoopbackDevice {
            ip: IpAddress::loopback(),
            netmask: IpAddress::new(255, 255, 255, 0),
            mac: MacAddress::loopback(),
            mtu: LOOPBACK_MTU,
            rx_buffer: [0u8; LOOPBACK_MTU],
            rx_len: 0,
            tx_buffer: [0u8; LOOPBACK_MTU],
            tx_len: 0,
        }
    }

    pub fn send(&mut self, data: &[u8]) -> bool {
        if data.len() > LOOPBACK_MTU {
            return false;
        }
        self.tx_len = data.len();
        self.tx_buffer[..data.len()].copy_from_slice(data);

        self.rx_len = data.len();
        self.rx_buffer[..data.len()].copy_from_slice(data);
        true
    }

    pub fn recv(&mut self, buffer: &mut [u8]) -> Option<usize> {
        if self.rx_len == 0 {
            return None;
        }
        let len = self.rx_len.min(buffer.len());
        buffer[..len].copy_from_slice(&self.rx_buffer[..len]);
        self.rx_len = 0;
        Some(len)
    }

    pub fn is_up(&self) -> bool {
        true
    }
}

pub static mut LOOPBACK: LoopbackDevice = LoopbackDevice::new();

pub fn init() {
    use crate::kernel::io::early_print;
    unsafe {
        early_print("[NET] Loopback: ");
        early_print(LOOPBACK.ip.to_string());
        early_print("\n");
    }
    early_print("[OK] Network stack initialized\n");
}

pub fn send(data: &[u8]) -> bool {
    if crate::kernel::virtio_net::is_initialized() {
        crate::kernel::virtio_net::send_raw(data)
    } else {
        unsafe { LOOPBACK.send(data) }
    }
}

pub fn recv(buffer: &mut [u8]) -> Option<usize> {
    if crate::kernel::virtio_net::is_initialized() {
        let n = crate::kernel::virtio_net::recv_raw(buffer);
        if n > 0 {
            return Some(n);
        }
        None // virtio initialized but no data — don't fall to loopback
    } else {
        unsafe { LOOPBACK.recv(buffer) }
    }
}

pub fn get_ip() -> IpAddress {
    if crate::kernel::virtio_net::is_initialized() {
        // QEMU SLIRP default: guest = 10.0.2.15
        IpAddress([10, 0, 2, 15])
    } else {
        unsafe { LOOPBACK.ip }
    }
}

pub fn get_mac() -> MacAddress {
    if crate::kernel::virtio_net::is_initialized() {
        crate::kernel::virtio_net::get_mac()
    } else {
        unsafe { LOOPBACK.mac }
    }
}

/// Gateway IP for QEMU SLIRP (10.0.2.2)
pub fn get_gateway() -> IpAddress {
    IpAddress([10, 0, 2, 2])
}

// ═══════════════════════════════════════════════════════════════════════════
// TCP Stack — connection management, segment processing, echo server
// ═══════════════════════════════════════════════════════════════════════════

pub const MAX_TCP_CONNECTIONS: usize = 8;
const TCP_BUF_SIZE: usize = 4096;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum TcpConnState {
    Closed,
    Listening,
    SynReceived,
    Established,
    CloseWait,
    FinWait1,
    FinWait2,
}

pub struct TcpConnection {
    pub id: usize,
    pub state: TcpConnState,
    pub local_port: u16,
    pub remote_port: u16,
    pub remote_ip: IpAddress,
    pub seq: u32,       // our sequence number
    pub ack: u32,       // expected remote sequence number
    pub rx_buf: [u8; TCP_BUF_SIZE],
    pub rx_head: usize,
    pub rx_tail: usize,
    pub tx_buf: [u8; TCP_BUF_SIZE],
    pub tx_head: usize,
    pub tx_tail: usize,
}

impl TcpConnection {
    pub const fn new(id: usize) -> Self {
        TcpConnection {
            id,
            state: TcpConnState::Closed,
            local_port: 0,
            remote_port: 0,
            remote_ip: IpAddress::loopback(),
            seq: 0,
            ack: 0,
            rx_buf: [0; TCP_BUF_SIZE],
            rx_head: 0,
            rx_tail: 0,
            tx_buf: [0; TCP_BUF_SIZE],
            tx_head: 0,
            tx_tail: 0,
        }
    }

    fn rx_push(&mut self, data: &[u8]) {
        for &b in data {
            let next = (self.rx_head + 1) % TCP_BUF_SIZE;
            if next != self.rx_tail {
                self.rx_buf[self.rx_head] = b;
                self.rx_head = next;
            }
        }
    }

    fn rx_available(&self) -> usize {
        if self.rx_head >= self.rx_tail {
            self.rx_head - self.rx_tail
        } else {
            TCP_BUF_SIZE - self.rx_tail + self.rx_head
        }
    }

    fn rx_drain(&mut self, buf: &mut [u8]) -> usize {
        let mut count = 0;
        while count < buf.len() && self.rx_tail != self.rx_head {
            buf[count] = self.rx_buf[self.rx_tail];
            self.rx_tail = (self.rx_tail + 1) % TCP_BUF_SIZE;
            count += 1;
        }
        count
    }

    fn tx_push(&mut self, data: &[u8]) -> bool {
        for &b in data {
            let next = (self.tx_head + 1) % TCP_BUF_SIZE;
            if next == self.tx_tail {
                return false; // full
            }
            self.tx_buf[self.tx_head] = b;
            self.tx_head = next;
        }
        true
    }

    fn tx_drain(&mut self, buf: &mut [u8]) -> usize {
        let mut count = 0;
        while count < buf.len() && self.tx_tail != self.tx_head {
            buf[count] = self.tx_buf[self.tx_tail];
            self.tx_tail = (self.tx_tail + 1) % TCP_BUF_SIZE;
            count += 1;
        }
        count
    }
}

pub static mut TCP_CONNS: [TcpConnection; MAX_TCP_CONNECTIONS] = [
    TcpConnection::new(0), TcpConnection::new(1),
    TcpConnection::new(2), TcpConnection::new(3),
    TcpConnection::new(4), TcpConnection::new(5),
    TcpConnection::new(6), TcpConnection::new(7),
];

/// Find a free TCP connection slot
pub fn tcp_alloc() -> Option<&'static mut TcpConnection> {
    unsafe {
        for conn in TCP_CONNS.iter_mut() {
            if conn.state == TcpConnState::Closed {
                return Some(conn);
            }
        }
    }
    None
}

/// Start listening on a port. Returns connection ID or -1.
pub fn tcp_listen(port: u16) -> i32 {
    // Check if already listening on this port
    unsafe {
        for conn in TCP_CONNS.iter_mut() {
            if conn.state == TcpConnState::Listening && conn.local_port == port {
                return conn.id as i32;
            }
        }
    }
    if let Some(conn) = tcp_alloc() {
        let id = conn.id;
        conn.state = TcpConnState::Listening;
        conn.local_port = port;
        conn.seq = 0x1000; // initial sequence number
        crate::kernel::io::early_print("[TCP] Listening on port ");
        crate::kernel::io::early_print_hex(port as usize);
        crate::kernel::io::early_print("\n");
        id as i32
    } else {
        -1
    }
}

/// Send data on an established connection
pub fn tcp_send(conn_id: usize, data: &[u8]) -> bool {
    unsafe {
        if let Some(conn) = TCP_CONNS.get_mut(conn_id) {
            if conn.state == TcpConnState::Established {
                conn.tx_push(data);
                // Build and send the data segment
                tcp_send_segment(conn, tcp::FLAG_ACK | tcp::FLAG_PSH, data);
                return true;
            }
        }
    }
    false
}

/// Receive data from a connection
pub fn tcp_recv(conn_id: usize, buf: &mut [u8]) -> usize {
    unsafe {
        if let Some(conn) = TCP_CONNS.get_mut(conn_id) {
            conn.rx_drain(buf)
        } else {
            0
        }
    }
}

/// Close a connection (H14: fixed state machine — active close goes to FinWait1, not CloseWait)
pub fn tcp_close(conn_id: usize) {
    unsafe {
        if let Some(conn) = TCP_CONNS.get_mut(conn_id) {
            if conn.state == TcpConnState::Established {
                tcp_send_segment(conn, tcp::FLAG_FIN | tcp::FLAG_ACK, &[]);
                conn.state = TcpConnState::FinWait1;
            } else {
                conn.state = TcpConnState::Closed;
            }
            conn.local_port = 0;
            conn.remote_port = 0;
        }
    }
}

/// Build and send a TCP segment
fn tcp_send_segment(conn: &mut TcpConnection, flags: u16, payload: &[u8]) {
    let src_ip = get_ip();
    let dst_ip = conn.remote_ip;
    let src_mac = get_mac();
    let dst_mac = arp::resolve(dst_ip).unwrap_or(MacAddress::loopback());

    // Clamp payload to fit within frame buffer (1214 = 14 eth + 20 ip + 20 tcp + payload)
    const MAX_TCP_PAYLOAD: usize = 1160;
    let payload = if payload.len() > MAX_TCP_PAYLOAD { &payload[..MAX_TCP_PAYLOAD] } else { payload };

    let mut tcp_buf = [0u8; 1200]; // max segment size
    let tcp_len = 20 + payload.len();

    // Build TCP header manually (20 bytes)
    tcp_buf[0] = (conn.local_port >> 8) as u8;
    tcp_buf[1] = (conn.local_port & 0xFF) as u8;
    tcp_buf[2] = (conn.remote_port >> 8) as u8;
    tcp_buf[3] = (conn.remote_port & 0xFF) as u8;
    // Sequence number (big-endian)
    tcp_buf[4] = (conn.seq >> 24) as u8;
    tcp_buf[5] = (conn.seq >> 16) as u8;
    tcp_buf[6] = (conn.seq >> 8) as u8;
    tcp_buf[7] = (conn.seq & 0xFF) as u8;
    // Ack number (big-endian)
    tcp_buf[8] = (conn.ack >> 24) as u8;
    tcp_buf[9] = (conn.ack >> 16) as u8;
    tcp_buf[10] = (conn.ack >> 8) as u8;
    tcp_buf[11] = (conn.ack & 0xFF) as u8;
    // Data offset (5 = 20 bytes) + flags
    tcp_buf[12] = 0x50; // data offset = 5 words
    tcp_buf[13] = flags as u8;
    // Window size
    tcp_buf[14] = (TCP_BUF_SIZE >> 8) as u8;
    tcp_buf[15] = (TCP_BUF_SIZE & 0xFF) as u8;
    // Checksum placeholder (0)
    tcp_buf[16] = 0;
    tcp_buf[17] = 0;
    // Urgent pointer
    tcp_buf[18] = 0;
    tcp_buf[19] = 0;

    // Copy payload
    tcp_buf[20..20 + payload.len()].copy_from_slice(payload);

    // Compute TCP checksum (pseudo-header + segment)
    let tcp_len_u16 = tcp_len as u16;
    let mut csum: u32 = 0;
    for i in (0..4).step_by(2) {
        csum += (src_ip.0[i] as u32) << 8 | src_ip.0[i + 1] as u32;
        csum += (dst_ip.0[i] as u32) << 8 | dst_ip.0[i + 1] as u32;
    }
    csum += ipv4::PROTO_TCP as u32;
    csum += tcp_len_u16 as u32;
    for i in (0..tcp_len).step_by(2) {
        let word = if i + 1 < tcp_len {
            ((tcp_buf[i] as u32) << 8) | (tcp_buf[i + 1] as u32)
        } else {
            (tcp_buf[i] as u32) << 8
        };
        csum += word;
    }
    while csum >> 16 != 0 {
        csum = (csum & 0xFFFF) + (csum >> 16);
    }
    let csum_val = !csum as u16;
    tcp_buf[16] = (csum_val >> 8) as u8;
    tcp_buf[17] = (csum_val & 0xFF) as u8;

    // Build IPv4 header
    let ip_len = 20 + tcp_len;
    let ip_hdr = ipv4::Header::new(src_ip, dst_ip, ipv4::PROTO_TCP, ip_len as u16);
    let eth_hdr = eth::Frame::new(src_mac, dst_mac, eth::ETH_IPV4);

    // Assemble full frame
    let mut frame = [0u8; 14 + 1200];
    let mut offset = 0;
    let eth_bytes = unsafe { core::slice::from_raw_parts(&eth_hdr as *const _ as *const u8, 14) };
    frame[..14].copy_from_slice(eth_bytes);
    offset += 14;
    let ip_bytes = unsafe { core::slice::from_raw_parts(&ip_hdr as *const _ as *const u8, 20) };
    frame[offset..offset + 20].copy_from_slice(ip_bytes);
    offset += 20;
    frame[offset..offset + tcp_len].copy_from_slice(&tcp_buf[..tcp_len]);
    offset += tcp_len;
    // Pad to minimum Ethernet frame size (60 bytes without FCS)
    if offset < 60 {
        offset = 60;
    }

    // Advance sequence number: SYN and FIN each consume 1, payload advances by len
    if flags & tcp::FLAG_SYN != 0 { conn.seq = conn.seq.wrapping_add(1); }
    if !payload.is_empty() { conn.seq = conn.seq.wrapping_add(payload.len() as u32); }
    if flags & tcp::FLAG_FIN != 0 { conn.seq = conn.seq.wrapping_add(1); }

    send(&frame[..offset]);
}

/// Process an incoming TCP segment (called from packet dispatch)
pub fn tcp_handle_segment(
    src_ip: IpAddress,
    dst_ip: IpAddress,
    tcp_data: &[u8],
    ip_total_len: u16,
) -> Option<()> {
    if tcp_data.len() < 20 {
        return None;
    }

    let src_port = ((tcp_data[0] as u16) << 8) | (tcp_data[1] as u16);
    let dst_port = ((tcp_data[2] as u16) << 8) | (tcp_data[3] as u16);
    let seq_num = ((tcp_data[4] as u32) << 24)
        | ((tcp_data[5] as u32) << 16)
        | ((tcp_data[6] as u32) << 8)
        | (tcp_data[7] as u32);
    let _ack_num = ((tcp_data[8] as u32) << 24)
        | ((tcp_data[9] as u32) << 16)
        | ((tcp_data[10] as u32) << 8)
        | (tcp_data[11] as u32);
    let flags = tcp_data[13] as u16 | ((tcp_data[12] as u16 & 0x01) << 8);
    let data_offset = ((tcp_data[12] >> 4) & 0x0F) as usize;
    let payload_start = data_offset * 4;
    // Use IP total length to get actual TCP segment size, excluding Ethernet padding
    let tcp_seg_len = (ip_total_len as usize).saturating_sub(20); // subtract IP header
    let tcp_data_len = tcp_seg_len.saturating_sub(payload_start);
    let payload = if tcp_data_len > 0 && payload_start + tcp_data_len <= tcp_data.len() {
        &tcp_data[payload_start..payload_start + tcp_data_len]
    } else {
        &[]
    };

    // Find matching connection
    unsafe {
        for conn in TCP_CONNS.iter_mut() {
            match conn.state {
                TcpConnState::Listening => {
                    if conn.local_port == dst_port && flags & tcp::FLAG_SYN != 0 {
                        conn.state = TcpConnState::SynReceived;
                        conn.remote_port = src_port;
                        conn.remote_ip = src_ip;
                        conn.ack = seq_num.wrapping_add(1);
                        conn.seq = 0x2000;
                        crate::kernel::io::early_print("[TCP] SYN on port ");
                        crate::kernel::io::early_print_hex(dst_port as usize);
                        crate::kernel::io::early_print("\n");
                        tcp_send_segment(conn, tcp::FLAG_SYN | tcp::FLAG_ACK, &[]);
                        return Some(());
                    }
                }
                TcpConnState::Established | TcpConnState::SynReceived => {
                    if conn.local_port == dst_port
                        && conn.remote_port == src_port
                        && conn.remote_ip.0 == src_ip.0
                    {
                        // ACK our SYN+ACK (three-way handshake complete)
                        if conn.state == TcpConnState::SynReceived && flags & tcp::FLAG_ACK != 0 {
                            conn.state = TcpConnState::Established;
                            // Reset rx buffer for fresh connection
                            conn.rx_head = 0;
                            conn.rx_tail = 0;
                            return Some(());
                        }

                        // Process incoming data — only if we actually got payload
                        if !payload.is_empty() {
                            conn.rx_push(payload);
                            conn.ack = seq_num.wrapping_add(payload.len() as u32);
                            // Send ACK for the data
                            tcp_send_segment(conn, tcp::FLAG_ACK, &[]);
                        }

                        // Handle FIN (H15: FIN consumes 1 seq number in addition to payload)
                        if flags & tcp::FLAG_FIN != 0 {
                            let payload_len = payload.len() as u32;
                            conn.ack = seq_num.wrapping_add(payload_len + 1);
                            tcp_send_segment(conn, tcp::FLAG_ACK, &[]);
                            conn.state = TcpConnState::CloseWait;
                            crate::kernel::io::early_print("[TCP] Connection closed by remote\n");
                        }

                        return Some(());
                    }
                }
                _ => {}
            }
        }
    }
    None
}

// ═══════════════════════════════════════════════════════════════════════════
// TCP Echo Server — listens on port 7, echoes back all received data
// ═══════════════════════════════════════════════════════════════════════════

static mut ECHO_SERVER_CONN: i32 = -1;
static mut ECHO_SERVER_RUNNING: bool = false;

/// Start the TCP echo server on port 7
pub fn tcp_echo_server_start() -> bool {
    unsafe {
        if ECHO_SERVER_RUNNING {
            crate::kernel::io::early_print("[TCP] Echo server already running\n");
            return false;
        }
        let id = tcp_listen(7);
        if id >= 0 {
            ECHO_SERVER_CONN = id;
            ECHO_SERVER_RUNNING = true;
            crate::kernel::io::early_print("[TCP] Echo server started on port 7\n");
            true
        } else {
            crate::kernel::io::early_print("[TCP] Failed to start echo server\n");
            false
        }
    }
}

/// Tick the echo server — call periodically to process data
pub fn tcp_echo_server_tick() {
    unsafe {
        if !ECHO_SERVER_RUNNING || ECHO_SERVER_CONN < 0 {
            return;
        }
        let conn_id = ECHO_SERVER_CONN as usize;
        if let Some(conn) = TCP_CONNS.get_mut(conn_id) {
            // If connection was closed by remote (FIN received), re-listen
            if conn.state == TcpConnState::CloseWait {
                crate::kernel::io::early_print("[TCP] Connection closed, re-listening\n");
                let local_port = conn.local_port;
                *conn = TcpConnection::new(conn_id);
                conn.local_port = local_port;
                conn.state = TcpConnState::Listening;
                return;
            }

            if conn.state == TcpConnState::Established && conn.rx_available() > 0 {
                let mut buf = [0u8; 512];
                let n = conn.rx_drain(&mut buf);
                if n > 0 {
                    tcp_send(conn_id, &buf[..n]);
                }
            }
        }
    }
}

/// Stop the echo server
pub fn tcp_echo_server_stop() {
    unsafe {
        if ECHO_SERVER_RUNNING && ECHO_SERVER_CONN >= 0 {
            tcp_close(ECHO_SERVER_CONN as usize);
            ECHO_SERVER_RUNNING = false;
            ECHO_SERVER_CONN = -1;
            crate::kernel::io::early_print("[TCP] Echo server stopped\n");
        }
    }
}

/// Simple TCP client — connect to a port on loopback and send data
pub fn tcp_client_test(port: u16, data: &[u8]) -> bool {
    if let Some(conn) = tcp_alloc() {
        let id = conn.id;
        conn.state = TcpConnState::Established; // simplified: skip handshake on loopback
        conn.local_port = 10000 + id as u16;
        conn.remote_port = port;
        conn.remote_ip = get_ip();
        conn.seq = 0x3000;
        conn.ack = 0;

        crate::kernel::io::early_print("[TCP] Client connected to port ");
        crate::kernel::io::early_print_hex(port as usize);
        crate::kernel::io::early_print("\n");

        // Send data
        tcp_send(id, data);
        true
    } else {
        crate::kernel::io::early_print("[TCP] No free connections\n");
        false
    }
}

/// TCP connect to a remote IP:port with real 3-way handshake.
/// Returns Some(conn_id) on success, None on failure.
pub fn tcp_connect(dst_ip: IpAddress, dst_port: u16) -> Option<u32> {
    let conn = tcp_alloc()?;
    let id = conn.id;
    let local_port = 30000 + id as u16;

    conn.local_port = local_port;
    conn.remote_port = dst_port;
    conn.remote_ip = dst_ip;
    conn.seq = 0x1000;
    conn.ack = 0;
    conn.state = TcpConnState::Closed;

    crate::kernel::io::early_print("[TCP] Connecting to ");
    crate::kernel::net::print_ip(dst_ip);
    crate::kernel::io::early_print(":");
    crate::kernel::io::early_print_hex(dst_port as usize);
    crate::kernel::io::early_print(" seq=");
    crate::kernel::io::early_print_hex(conn.seq as usize);
    crate::kernel::io::early_print("\n");

    // Send SYN
    tcp_send_segment(conn, tcp::FLAG_SYN, &[]);

    // Mark as in-handshake so tcp_alloc() won't reclaim this slot while we wait
    conn.state = TcpConnState::SynReceived;

    // Wait for SYN-ACK (up to 100ms = ~10 ticks at 100Hz)
    let start_tick = crate::kernel::time::get_ticks();
    let mut got_syn_ack = false;

    while crate::kernel::time::get_ticks() - start_tick < 10 {
        // Process incoming packets
        crate::kernel::net::netpoll_process();

        // Check if we received SYN-ACK (handler transitions SynReceived→Established)
        if conn.state == TcpConnState::Established {
            got_syn_ack = true;
            break;
        }

        // Yield to other tasks
        if crate::userspace::syscall_shim::shim_check_preempt() {
            crate::userspace::syscall_shim::shim_yield();
        }
    }

    if !got_syn_ack {
        crate::kernel::io::early_print("[TCP] SYN-ACK timeout\n");
        conn.state = TcpConnState::Closed;
        return None;
    }

    // Send ACK (completing handshake) — H16: seq already advanced by SYN in tcp_send_segment
    tcp_send_segment(conn, tcp::FLAG_ACK, &[]);

    crate::kernel::io::early_print("[TCP] Connected, conn_id=");
    crate::kernel::io::early_print_hex(id);
    crate::kernel::io::early_print("\n");

    Some(id as u32)
}

/// DNS resolution using UDP port 53.
/// Returns Some(ip) on success, None on failure.
pub fn dns_resolve(hostname: &str) -> Option<u32> {
    crate::kernel::io::early_print("[DNS] Resolving ");
    crate::kernel::io::early_print(hostname);
    crate::kernel::io::early_print("\n");

    // Build DNS query for A record
    let mut query = [0u8; 512];
    let mut pos = 0;

    // Transaction ID
    let tid: u16 = 0xABCD;
    query[pos] = (tid >> 8) as u8; pos += 1;
    query[pos] = (tid & 0xFF) as u8; pos += 1;

    // Flags: standard query, recursion desired
    query[pos] = 0x01; pos += 1; // QR=0, Opcode=0, RD=1
    query[pos] = 0x00; pos += 1; // RA=0, Z=0, RCODE=0

    // Questions: 1
    query[pos] = 0x00; pos += 1;
    query[pos] = 0x01; pos += 1;

    // Answers, Authority, Additional: 0
    query[pos] = 0x00; pos += 1; // ANCOUNT high
    query[pos] = 0x00; pos += 1; // ANCOUNT low
    query[pos] = 0x00; pos += 1; // NSCOUNT
    query[pos] = 0x00; pos += 1;
    query[pos] = 0x00; pos += 1; // ARCOUNT
    query[pos] = 0x00; pos += 1;

    // Question: hostname as DNS labels
    let hb = hostname.as_bytes();
    let mut i = 0;
    while i < hb.len() {
        let label_start = i;
        while i < hb.len() && hb[i] != b'.' { i += 1; }
        let label_len = i - label_start;
        if label_len > 0 && label_len < 63 {
            // Bounds check: ensure label length + label data + root label + type/class fits
            if pos + 1 + label_len > 505 { break; }
            query[pos] = label_len as u8; pos += 1;
            let mut j = label_start;
            while j < i {
                query[pos] = hb[j]; pos += 1;
                j += 1;
            }
        }
        if i < hb.len() { i += 1; } // skip dot
    }
    query[pos] = 0x00; pos += 1; // root label

    // Type: A (1)
    query[pos] = 0x00; pos += 1;
    query[pos] = 0x01; pos += 1;

    // Class: IN (1)
    query[pos] = 0x00; pos += 1;
    query[pos] = 0x01; pos += 1;

    // Send DNS query to 8.8.8.8:53 via UDP
    let dns_server = IpAddress([8, 8, 8, 8]);
    let sock_id = udp_bind(53535);
    if sock_id >= 0 {
        let sock_id = sock_id as usize;
        if udp_send(sock_id, dns_server, 53, &query[..pos]) {
            // Wait for response (up to 50ms)
            let start = crate::kernel::time::get_ticks();
            let mut resp_buf = [0u8; 512];

            while crate::kernel::time::get_ticks() - start < 5 {
                let (len, src_ip, _src_port) = udp_recv(sock_id, &mut resp_buf);
                if len >= 12 && src_ip.0[0] == 8 && src_ip.0[1] == 8 && src_ip.0[2] == 8 && src_ip.0[3] == 8 {
                        // Parse DNS response
                        let answer_count = ((resp_buf[6] as u16) << 8) | (resp_buf[7] as u16);

                        // Skip header (12 bytes) + question section
                        let mut off = 12;
                        // Skip question name
                        while off < len && resp_buf[off] != 0 { off += 1; }
                        off += 1; // skip null terminator
                        off += 4; // skip QTYPE + QCLASS

                        // Parse answers
                        for _ in 0..answer_count {
                            if off >= len { break; }
                            // Skip name (could be pointer)
                            if resp_buf[off] & 0xC0 == 0xC0 {
                                off += 2; // compressed name
                            } else {
                                while off < len && resp_buf[off] != 0 { off += 1; }
                                off += 1;
                            }
                            if off + 10 > len { break; }
                            let rtype = ((resp_buf[off] as u16) << 8) | (resp_buf[off + 1] as u16);
                            off += 2; // TYPE
                            off += 2; // CLASS
                            off += 4; // TTL
                            let rdlength = ((resp_buf[off] as u16) << 8) | (resp_buf[off + 1] as u16) as u16;
                            off += 2; // RDLENGTH

                            if rtype == 1 && rdlength == 4 && off + 4 <= len {
                                // A record
                                let ip = ((resp_buf[off] as u32) << 24)
                                    | ((resp_buf[off + 1] as u32) << 16)
                                    | ((resp_buf[off + 2] as u32) << 8)
                                    | (resp_buf[off + 3] as u32);
                                udp_close(sock_id);

                                crate::kernel::io::early_print("[DNS] Resolved to ");
                                crate::kernel::net::print_ip(IpAddress([
                                    ((ip >> 24) & 0xFF) as u8,
                                    ((ip >> 16) & 0xFF) as u8,
                                    ((ip >> 8) & 0xFF) as u8,
                                    (ip & 0xFF) as u8,
                                ]));
                                crate::kernel::io::early_print("\n");

                                return Some(ip);
                            }
                            off += rdlength as usize;
                        }
                    }
                    if crate::userspace::syscall_shim::shim_check_preempt() {
                        crate::userspace::syscall_shim::shim_yield();
                    }
                }
                udp_close(sock_id);
            } else {
                udp_close(sock_id);
            }
        }

    crate::kernel::io::early_print("[DNS] Resolution failed\n");
    None
}
fn ipv4_checksum(header: &[u8]) -> u16 {
    let mut sum: u32 = 0;
    let mut i = 0;
    while i + 1 < header.len() {
        sum += ((header[i] as u32) << 8) | (header[i + 1] as u32);
        i += 2;
    }
    while sum > 0xFFFF {
        sum = (sum & 0xFFFF) + (sum >> 16);
    }
    let checksum = !sum as u16;
    if checksum == 0 { 0xFFFF } else { checksum }
}

/// Print an IP address to serial.
pub fn print_ip(ip: IpAddress) {
    crate::kernel::io::early_print_hex(ip.0[0] as usize);
    crate::kernel::io::early_print(".");
    crate::kernel::io::early_print_hex(ip.0[1] as usize);
    crate::kernel::io::early_print(".");
    crate::kernel::io::early_print_hex(ip.0[2] as usize);
    crate::kernel::io::early_print(".");
    crate::kernel::io::early_print_hex(ip.0[3] as usize);
}

// ═══════════════════════════════════════════════════════════════════════════
// UDP Stack — datagram sockets, echo server, send/receive
// ═══════════════════════════════════════════════════════════════════════════

pub const MAX_UDP_SOCKETS: usize = 8;
const UDP_BUF_SIZE: usize = 4096;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum UdpSockState {
    Closed,
    Bound,
}

pub struct UdpSocket {
    pub id: usize,
    pub state: UdpSockState,
    pub local_port: u16,
    pub remote_ip: IpAddress,
    pub remote_port: u16,
    pub rx_buf: [u8; UDP_BUF_SIZE],
    pub rx_head: usize,
    pub rx_tail: usize,
    pub rx_src_ip: IpAddress,
    pub rx_src_port: u16,
}

impl UdpSocket {
    pub const fn new(id: usize) -> Self {
        UdpSocket {
            id,
            state: UdpSockState::Closed,
            local_port: 0,
            remote_ip: IpAddress::loopback(),
            remote_port: 0,
            rx_buf: [0; UDP_BUF_SIZE],
            rx_head: 0,
            rx_tail: 0,
            rx_src_ip: IpAddress::loopback(),
            rx_src_port: 0,
        }
    }

    fn rx_push(&mut self, data: &[u8], src_ip: IpAddress, src_port: u16) {
        // Store source info so recv knows who sent
        self.rx_src_ip = src_ip;
        self.rx_src_port = src_port;
        for &b in data {
            let next = (self.rx_head + 1) % UDP_BUF_SIZE;
            if next != self.rx_tail {
                self.rx_buf[self.rx_head] = b;
                self.rx_head = next;
            }
        }
    }

    fn rx_available(&self) -> usize {
        if self.rx_head >= self.rx_tail {
            self.rx_head - self.rx_tail
        } else {
            UDP_BUF_SIZE - self.rx_tail + self.rx_head
        }
    }

    fn rx_drain(&mut self, buf: &mut [u8]) -> usize {
        let mut count = 0;
        while count < buf.len() && self.rx_tail != self.rx_head {
            buf[count] = self.rx_buf[self.rx_tail];
            self.rx_tail = (self.rx_tail + 1) % UDP_BUF_SIZE;
            count += 1;
        }
        count
    }
}

pub static mut UDP_SOCKETS: [UdpSocket; MAX_UDP_SOCKETS] = [
    UdpSocket::new(0), UdpSocket::new(1),
    UdpSocket::new(2), UdpSocket::new(3),
    UdpSocket::new(4), UdpSocket::new(5),
    UdpSocket::new(6), UdpSocket::new(7),
];

/// Bind a UDP socket to a local port
pub fn udp_bind(port: u16) -> i32 {
    unsafe {
        // Check if already bound
        for sock in UDP_SOCKETS.iter() {
            if sock.state == UdpSockState::Bound && sock.local_port == port {
                return sock.id as i32;
            }
        }
        for sock in UDP_SOCKETS.iter_mut() {
            if sock.state == UdpSockState::Closed {
                sock.state = UdpSockState::Bound;
                sock.local_port = port;
                crate::kernel::io::early_print("[UDP] Bound to port ");
                crate::kernel::io::early_print_hex(port as usize);
                crate::kernel::io::early_print("\n");
                return sock.id as i32;
            }
        }
    }
    -1
}

/// Send a UDP datagram
pub fn udp_send(sock_id: usize, dst_ip: IpAddress, dst_port: u16, data: &[u8]) -> bool {
    unsafe {
        let local_port = if let Some(sock) = UDP_SOCKETS.get(sock_id) {
            if sock.state != UdpSockState::Bound { return false; }
            sock.local_port
        } else {
            return false;
        };

        let src_ip = get_ip();
        let src_mac = get_mac();
        let dst_mac = arp::resolve(dst_ip).unwrap_or(MacAddress::loopback());

        // Bounds check: prevent buffer overflow (H17)
        if data.len() > 1400 {
            return false;
        }

        // Build UDP header (8 bytes)
        let udp_len = 8 + data.len();
        let mut udp_buf = [0u8; 8 + 1400]; // max safe payload
        udp_buf[0] = (local_port >> 8) as u8;
        udp_buf[1] = (local_port & 0xFF) as u8;
        udp_buf[2] = (dst_port >> 8) as u8;
        udp_buf[3] = (dst_port & 0xFF) as u8;
        udp_buf[4] = (udp_len >> 8) as u8;
        udp_buf[5] = (udp_len & 0xFF) as u8;
        udp_buf[6] = 0; // checksum (optional for UDP)
        udp_buf[7] = 0;
        udp_buf[8..8 + data.len()].copy_from_slice(data);

        // Calculate UDP checksum
        let mut csum: u32 = 0;
        // Pseudo-header
        for i in (0..4).step_by(2) {
            csum += (src_ip.0[i] as u32) << 8 | src_ip.0[i + 1] as u32;
            csum += (dst_ip.0[i] as u32) << 8 | dst_ip.0[i + 1] as u32;
        }
        csum += ipv4::PROTO_UDP as u32;
        csum += udp_len as u32;
        // UDP header + data
        for i in (0..udp_len).step_by(2) {
            let word = if i + 1 < udp_len {
                ((udp_buf[i] as u32) << 8) | (udp_buf[i + 1] as u32)
            } else {
                (udp_buf[i] as u32) << 8
            };
            csum += word;
        }
        while csum >> 16 != 0 {
            csum = (csum & 0xFFFF) + (csum >> 16);
        }
        let csum_val = if !csum as u16 == 0 { 0xFFFF } else { !csum as u16 };
        udp_buf[6] = (csum_val >> 8) as u8;
        udp_buf[7] = (csum_val & 0xFF) as u8;

        // Build IPv4 header
        let ip_len = 20 + udp_len;
        let ip_hdr = ipv4::Header::new(src_ip, dst_ip, ipv4::PROTO_UDP, ip_len as u16);
        let eth_hdr = eth::Frame::new(src_mac, dst_mac, eth::ETH_IPV4);

        // Assemble frame
        let mut frame = [0u8; 14 + 20 + 8 + 1400];
        let mut off = 0;
        let eth_bytes = unsafe { core::slice::from_raw_parts(&eth_hdr as *const _ as *const u8, 14) };
        frame[..14].copy_from_slice(eth_bytes);
        off += 14;
        let ip_bytes = unsafe { core::slice::from_raw_parts(&ip_hdr as *const _ as *const u8, 20) };
        frame[off..off + 20].copy_from_slice(ip_bytes);
        off += 20;
        frame[off..off + udp_len].copy_from_slice(&udp_buf[..udp_len]);
        off += udp_len;

        send(&frame[..off])
    }
}

/// Receive a UDP datagram from a bound socket
pub fn udp_recv(sock_id: usize, buf: &mut [u8]) -> (usize, IpAddress, u16) {
    unsafe {
        if let Some(sock) = UDP_SOCKETS.get_mut(sock_id) {
            let src = (sock.rx_src_ip, sock.rx_src_port);
            let n = sock.rx_drain(buf);
            return (n, src.0, src.1);
        }
    }
    (0, IpAddress::loopback(), 0)
}

/// Process an incoming UDP segment
pub fn udp_handle_segment(src_ip: IpAddress, udp_data: &[u8]) {
    if udp_data.len() < 8 {
        return;
    }
    let src_port = ((udp_data[0] as u16) << 8) | (udp_data[1] as u16);
    let dst_port = ((udp_data[2] as u16) << 8) | (udp_data[3] as u16);
    let payload = &udp_data[8..];

    unsafe {
        for sock in UDP_SOCKETS.iter_mut() {
            if sock.state == UdpSockState::Bound && sock.local_port == dst_port {
                sock.rx_push(payload, src_ip, src_port);
                crate::kernel::io::early_print("[UDP] Received ");
                crate::kernel::io::early_print_hex(payload.len());
                crate::kernel::io::early_print(" bytes on port ");
                crate::kernel::io::early_print_hex(dst_port as usize);
                crate::kernel::io::early_print("\n");
                return;
            }
        }
    }
    crate::kernel::io::early_print("[UDP] No listener on port ");
    crate::kernel::io::early_print_hex(dst_port as usize);
    crate::kernel::io::early_print("\n");
}

/// Close a UDP socket
pub fn udp_close(sock_id: usize) {
    unsafe {
        if let Some(sock) = UDP_SOCKETS.get_mut(sock_id) {
            sock.state = UdpSockState::Closed;
            sock.local_port = 0;
        }
    }
}

// ═══════════════════════════════════════════════════════════════════════════
// UDP Echo Server — listens on port 9, echoes back all received datagrams
// ═══════════════════════════════════════════════════════════════════════════

static mut UDP_ECHO_SOCK: i32 = -1;
static mut UDP_ECHO_RUNNING: bool = false;

pub fn udp_echo_server_start() -> bool {
    unsafe {
        if UDP_ECHO_RUNNING {
            crate::kernel::io::early_print("[UDP] Echo server already running\n");
            return false;
        }
        let id = udp_bind(9);
        if id >= 0 {
            UDP_ECHO_SOCK = id;
            UDP_ECHO_RUNNING = true;
            crate::kernel::io::early_print("[UDP] Echo server started on port 9\n");
            true
        } else {
            crate::kernel::io::early_print("[UDP] Failed to start echo server\n");
            false
        }
    }
}

/// Tick the UDP echo server — echo back any received datagrams
pub fn udp_echo_server_tick() {
    unsafe {
        if !UDP_ECHO_RUNNING || UDP_ECHO_SOCK < 0 {
            return;
        }
        let sock_id = UDP_ECHO_SOCK as usize;
        let mut buf = [0u8; 512];
        let (n, src_ip, src_port) = udp_recv(sock_id, &mut buf);
        if n > 0 {
            // Echo back to sender
            udp_send(sock_id, src_ip, src_port, &buf[..n]);
        }
    }
}

pub fn udp_echo_server_stop() {
    unsafe {
        if UDP_ECHO_RUNNING && UDP_ECHO_SOCK >= 0 {
            udp_close(UDP_ECHO_SOCK as usize);
            UDP_ECHO_RUNNING = false;
            UDP_ECHO_SOCK = -1;
            crate::kernel::io::early_print("[UDP] Echo server stopped\n");
        }
    }
}

/// Send a UDP test datagram to a port on loopback
pub fn udp_client_test(port: u16, data: &[u8]) -> bool {
    if let Some(sock) = unsafe { UDP_SOCKETS.iter_mut().find(|s| s.state == UdpSockState::Closed) } {
        let id = sock.id;
        sock.state = UdpSockState::Bound;
        sock.local_port = 20000 + id as u16;
        crate::kernel::io::early_print("[UDP] Sending ");
        crate::kernel::io::early_print_hex(data.len());
        crate::kernel::io::early_print(" bytes to port ");
        crate::kernel::io::early_print_hex(port as usize);
        crate::kernel::io::early_print("\n");
        udp_send(id, get_ip(), port, data);
        true
    } else {
        crate::kernel::io::early_print("[UDP] No free sockets\n");
        false
    }
}

/// Process pending network packets — callable from any context (shell, background task, timer)
pub fn netpoll_process() {
    let mut buf = [0u8; 2048];

    for _ in 0..16 {
        let n = match recv(&mut buf) {
            Some(n) => n,
            None => break,
        };

        if n < 14 {
            continue;
        }

        let eth_type = ((buf[12] as u16) << 8) | (buf[13] as u16);
        let ip_start = 14;

        match eth_type {
            0x0800 => {
                if n < ip_start + 20 {
                    continue;
                }
                let proto = buf[ip_start + 9];
                let src_ip = IpAddress::new(buf[ip_start + 12], buf[ip_start + 13], buf[ip_start + 14], buf[ip_start + 15]);
                let dst_ip = IpAddress::new(buf[ip_start + 16], buf[ip_start + 17], buf[ip_start + 18], buf[ip_start + 19]);

                match proto {
                    1 => {
                        let icmp_start = ip_start + 20;
                        if n >= icmp_start + 8 {
                            if buf[icmp_start] == 8 {
                                if let Some(reply) = handle_icmp_echo(&buf[icmp_start..]) {
                                    send(&reply);
                                }
                            }
                        }
                    }
                    6 => {
                        let tcp_start = ip_start + 20;
                        let ip_total_len = ((buf[ip_start + 2] as u16) << 8) | (buf[ip_start + 3] as u16);
                        if n >= tcp_start + 20 {
                            tcp_handle_segment(src_ip, dst_ip, &buf[tcp_start..], ip_total_len);
                        }
                    }
                    17 => {
                        let udp_start = ip_start + 20;
                        if n > udp_start + 8 {
                            udp_handle_segment(src_ip, &buf[udp_start..]);
                        }
                    }
                    _ => {}
                }
            }
            0x0806 => {
                if n >= 42 {
                    let arp_op = ((buf[20] as u16) << 8) | (buf[21] as u16);
                    let sender_ip = IpAddress::new(buf[28], buf[29], buf[30], buf[31]);
                    let sender_mac = MacAddress([buf[22], buf[23], buf[24], buf[25], buf[26], buf[27]]);
                    unsafe { arp::ARP_CACHE.update(sender_ip, sender_mac); }
                    if arp_op == 1 {
                        let my_ip = get_ip();
                        let target_ip = IpAddress::new(buf[38], buf[39], buf[40], buf[41]);
                        if target_ip.0 == my_ip.0 {
                            let my_mac = get_mac();
                            let mut reply = [0u8; 60];
                            reply[0..6].copy_from_slice(&sender_mac.0);
                            reply[6..12].copy_from_slice(&my_mac.0);
                            reply[12] = 0x08; reply[13] = 0x06;
                            reply[14] = 0x00; reply[15] = 0x01;
                            reply[16] = 0x08; reply[17] = 0x00;
                            reply[18] = 6;   reply[19] = 4;
                            reply[20] = 0x00; reply[21] = 0x02;
                            reply[22..28].copy_from_slice(&my_mac.0);
                            reply[28..32].copy_from_slice(&my_ip.0);
                            reply[32..38].copy_from_slice(&sender_mac.0);
                            reply[38..42].copy_from_slice(&sender_ip.0);
                            send(&reply);
                        }
                    }
                }
            }
            _ => {}
        }
    }

    tcp_echo_server_tick();
    udp_echo_server_tick();
}

/// Background kernel task entry point: polls network every tick, yields between
pub fn netpoll_background_task() {
    crate::kernel::io::early_print("[TASK] Netpoll background task started\n");
    loop {
        netpoll_process();
        // Yield to other tasks
        unsafe { crate::kernel::scheduler::SCHEDULER.yield_now(); }
    }
}
