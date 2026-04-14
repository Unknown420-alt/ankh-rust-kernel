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
            Header {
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
            }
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
        pub doff_flags: u8,
        pub window: u16,
        pub checksum: u16,
        pub urgent: u16,
    }

    pub const FLAG_FIN: u8 = 0x01;
    pub const FLAG_SYN: u8 = 0x02;
    pub const FLAG_RST: u8 = 0x04;
    pub const FLAG_PSH: u8 = 0x08;
    pub const FLAG_ACK: u8 = 0x10;

    impl Header {
        pub fn new(src_port: u16, dst_port: u16, seq: u32, ack: u32) -> Self {
            Header {
                src_port: src_port.to_be(),
                dst_port: dst_port.to_be(),
                seq: seq.to_be(),
                ack: ack.to_be(),
                doff_flags: 0x50,
                window: 65535u16.to_be(),
                checksum: 0,
                urgent: 0,
            }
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
    }

    pub const ECHO_REPLY: u8 = 0;
    pub const ECHO_REQUEST: u8 = 8;

    impl Header {
        pub fn new(type_code: u8) -> Self {
            Header {
                type_code,
                code: 0,
                checksum: 0,
            }
        }
    }
}

const LOOPBACK_MTU: usize = 65536;
const LOOPBACK_BUFFER_SIZE: usize = 256;

pub struct LoopbackDevice {
    pub ip: IpAddress,
    pub netmask: IpAddress,
    pub mac: MacAddress,
    pub mtu: usize,
    rx_buffer: [u8; LOOPBACK_BUFFER_SIZE],
    rx_len: usize,
    tx_buffer: [u8; LOOPBACK_BUFFER_SIZE],
    tx_len: usize,
}

impl LoopbackDevice {
    pub const fn new() -> Self {
        LoopbackDevice {
            ip: IpAddress::loopback(),
            netmask: IpAddress::new(255, 255, 255, 0),
            mac: MacAddress::loopback(),
            mtu: LOOPBACK_MTU,
            rx_buffer: [0u8; LOOPBACK_BUFFER_SIZE],
            rx_len: 0,
            tx_buffer: [0u8; LOOPBACK_BUFFER_SIZE],
            tx_len: 0,
        }
    }

    pub fn send(&mut self, data: &[u8]) -> bool {
        if data.len() > LOOPBACK_BUFFER_SIZE {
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
    unsafe { LOOPBACK.send(data) }
}

pub fn recv(buffer: &mut [u8]) -> Option<usize> {
    unsafe { LOOPBACK.recv(buffer) }
}

pub fn get_ip() -> IpAddress {
    unsafe { LOOPBACK.ip }
}

pub fn get_mac() -> MacAddress {
    unsafe { LOOPBACK.mac }
}
