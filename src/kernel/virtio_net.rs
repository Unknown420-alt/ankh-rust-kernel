//! VirtIO Network Device Driver — legacy I/O port (virtio 0.9 spec)
//!
//! Uses raw byte offsets into a single contiguous vring buffer.

use crate::kernel::{io, pci, net};

const QUEUE_LEN: usize = 256;
const BUF_SIZE: usize = 2048;
const RX_QUEUE: u16 = 0;
const TX_QUEUE: u16 = 1;
const VRING_DESC_F_WRITE: u16 = 2;

const IO_FEATS: u16 = 0x00;
const IO_FEATS_GUEST: u16 = 0x04;
const IO_QUEUE_PFN: u16 = 0x08;
const IO_QUEUE_SIZE: u16 = 0x0C;
const IO_QUEUE_SEL: u16 = 0x0E;
const IO_QUEUE_NOTIFY: u16 = 0x10;
const IO_STATUS: u16 = 0x12;

// virtio-net prepends this header to each received packet
// 10 bytes for v0.9, 12 bytes when VIRTIO_F_VERSION_1 (bit 32) is negotiated
const VIRTIO_NET_HDR_SIZE_V0: usize = 10;
const VIRTIO_NET_HDR_SIZE_V1: usize = 12;

// Vring layout: desc(4096) + avail(518+padding to 4096) + used(2054+padding to 4096)
const VRING_SIZE: usize = 12288; // 3 pages: desc + avail + used
const DESC_OFFSET: usize = 0;
const AVAIL_OFFSET: usize = 4096; // after desc table (exactly 1 page)
const USED_OFFSET: usize = 8192;  // after avail ring (exactly 2 pages)

/// One contiguous buffer per queue: desc table + avail ring + used ring
#[repr(C, align(4096))]
struct VringPage { data: [u8; VRING_SIZE] }

static mut RX_VRING_PAGE: VringPage = VringPage { data: [0u8; VRING_SIZE] };
static mut RX_BUFS: [[u8; BUF_SIZE]; QUEUE_LEN] = [[0; BUF_SIZE]; QUEUE_LEN];
static mut TX_VRING_PAGE: VringPage = VringPage { data: [0u8; VRING_SIZE] };
static mut TX_BUFS: [[u8; BUF_SIZE]; QUEUE_LEN] = [[0; BUF_SIZE]; QUEUE_LEN];

static mut NIC: NicState = NicState {
    base: 0, mac: net::MacAddress([0; 6]), ready: false, rx_used: 0, tx_next: 0, tx_inflight: 0,
    hdr_size: VIRTIO_NET_HDR_SIZE_V0,
};
struct NicState { base: u16, mac: net::MacAddress, ready: bool, rx_used: u16, tx_next: usize, hdr_size: usize, tx_inflight: u16 }

// Vring field accessors
unsafe fn desc_addr(vring: *mut u8, idx: usize) -> *mut u64 {
    vring.add(DESC_OFFSET + idx * 16) as *mut u64
}
unsafe fn desc_len(vring: *mut u8, idx: usize) -> *mut u32 {
    vring.add(DESC_OFFSET + idx * 16 + 8) as *mut u32
}
unsafe fn desc_flags(vring: *mut u8, idx: usize) -> *mut u16 {
    vring.add(DESC_OFFSET + idx * 16 + 12) as *mut u16
}
unsafe fn avail_idx_ptr(vring: *mut u8) -> *mut u16 {
    vring.add(AVAIL_OFFSET + 2) as *mut u16
}
unsafe fn avail_ring_ptr(vring: *mut u8, idx: usize) -> *mut u16 {
    vring.add(AVAIL_OFFSET + 4 + idx * 2) as *mut u16
}
unsafe fn used_idx_ptr(vring: *mut u8) -> *mut u16 {
    vring.add(USED_OFFSET + 2) as *mut u16
}
unsafe fn used_elem_ptr(vring: *mut u8, idx: usize) -> *mut [u32; 2] {
    vring.add(USED_OFFSET + 4 + idx * 8) as *mut [u32; 2]
}

pub fn init() -> bool {
    use crate::kernel::io::{early_print, early_print_hex};

    let dev = pci::pci_scan_device(0x1AF4, 0x1000)
        .or_else(|| pci::pci_scan_device(0x1AF4, 0x1041))
        .or_else(|| pci::pci_scan_device(0x1AF4, 0x1AF4));
    let dev = match dev { Some(d) => d, None => { early_print("[VIRTIO] No NIC\n"); return false; } };

    let bar0 = dev.bar0;
    if (bar0 & 1) == 0 { early_print("[VIRTIO] MMIO not supported\n"); return false; }
    let base = (bar0 & 0xFFFC) as u16;
    early_print("[VIRTIO] NIC at 0x");
    early_print_hex(base as usize);
    early_print("\n");
    unsafe { NIC.base = base; }

    unsafe { io::outb(base + IO_STATUS, 0); }
    unsafe { io::outb(base + IO_STATUS, 0x03); } // ACK + DRIVER

    let feats = unsafe { io::inl(base + IO_FEATS) };
    early_print("[VIRTIO] Feat: 0x");
    early_print_hex(feats as usize);
    early_print("\n");
    unsafe {
        io::outl(base + IO_FEATS_GUEST, feats);
        // Legacy virtio uses 10-byte header; v1 adds num_buffers (12 bytes)
        // QEMU legacy mode (disable-legacy=off) uses 10-byte header
        NIC.hdr_size = VIRTIO_NET_HDR_SIZE_V0;
    }

    unsafe {
        io::outw(base + IO_QUEUE_SEL, RX_QUEUE);
        early_print("[VIRTIO] RX sz=0x");
        early_print_hex(io::inw(base + IO_QUEUE_SIZE) as usize);
        early_print("\n");
        io::outw(base + IO_QUEUE_SEL, TX_QUEUE);
        early_print("[VIRTIO] TX sz=0x");
        early_print_hex(io::inw(base + IO_QUEUE_SIZE) as usize);
        early_print("\n");
    }

    // Set queue PFNs
    // The PFN must be a physical address. This kernel identity-maps the first 64MB,
    // so &raw mut of a static variable IS its physical address for addresses < 0x4000000.
    unsafe {
        io::outw(base + IO_QUEUE_SEL, RX_QUEUE);
        let rx = &raw mut RX_VRING_PAGE as *mut _ as u64;
        assert!(rx < 0x4000000, "VirtIO: vring not in identity-mapped region");
        io::outl(base + IO_QUEUE_PFN, (rx >> 12) as u32);
        io::outw(base + IO_QUEUE_SEL, TX_QUEUE);
        let tx = &raw mut TX_VRING_PAGE as *mut _ as u64;
        assert!(tx < 0x4000000, "VirtIO: vring not in identity-mapped region");
        io::outl(base + IO_QUEUE_PFN, (tx >> 12) as u32);
    }

    // Fill RX descriptors
    unsafe {
        let v = &mut RX_VRING_PAGE.data as *mut u8;
        for i in 0..QUEUE_LEN {
            *desc_addr(v, i) = &raw mut RX_BUFS[i] as *mut u8 as u64;
            *desc_len(v, i) = BUF_SIZE as u32;
            *desc_flags(v, i) = VRING_DESC_F_WRITE;
            *avail_ring_ptr(v, i) = i as u16;
        }
        *avail_idx_ptr(v) = QUEUE_LEN as u16;
        *used_idx_ptr(v) = 0;
        core::sync::atomic::compiler_fence(core::sync::atomic::Ordering::Release);
        NIC.rx_used = 0;
    }

    // Fill TX descriptors
    unsafe {
        let v = &mut TX_VRING_PAGE.data as *mut u8;
        for i in 0..QUEUE_LEN {
            *desc_addr(v, i) = &raw mut TX_BUFS[i] as *mut u8 as u64;
            *avail_ring_ptr(v, i) = i as u16;
        }
        *avail_idx_ptr(v) = 0;
        *used_idx_ptr(v) = 0;
    }

    // Read MAC
    unsafe {
        let lo = io::inl(base + 0x14);
        let mid = io::inw(base + 0x18);
        NIC.mac = net::MacAddress([
            lo as u8, (lo >> 8) as u8, (lo >> 16) as u8,
            (lo >> 24) as u8, mid as u8, (mid >> 8) as u8,
        ]);
        early_print("[VIRTIO] MAC: ");
        for i in 0..6 { early_print_hex(NIC.mac.0[i] as usize); if i < 5 { early_print(":"); } }
        early_print("\n");
    }

    // DRIVER_OK then notify
    unsafe {
        io::outb(base + IO_STATUS, 0x0F);
        NIC.ready = true;
        io::outw(base + IO_QUEUE_NOTIFY, RX_QUEUE);
    }

    early_print("[VIRTIO] Ready\n");
    true
}

pub fn send_raw(frame: &[u8]) -> bool {
    unsafe {
        if !NIC.ready || frame.len() + VIRTIO_NET_HDR_SIZE_V0 > BUF_SIZE { return false; }
        while NIC.tx_inflight >= QUEUE_LEN as u16 { process_tx_used(); }
        let base = NIC.base;
        let idx = NIC.tx_next % QUEUE_LEN;
        // Legacy virtio-net requires a 10-byte virtio_net_hdr before the Ethernet frame
        let hdr = &mut TX_BUFS[idx][..VIRTIO_NET_HDR_SIZE_V0];
        hdr.fill(0); // flags=0, csum_start=0, csum_offset=0
        TX_BUFS[idx][VIRTIO_NET_HDR_SIZE_V0..VIRTIO_NET_HDR_SIZE_V0 + frame.len()].copy_from_slice(frame);
        let v = &mut TX_VRING_PAGE.data as *mut u8;
        *desc_addr(v, idx) = &raw mut TX_BUFS[idx] as *mut u8 as u64;
        *desc_len(v, idx) = (frame.len() + VIRTIO_NET_HDR_SIZE_V0) as u32;
        *desc_flags(v, idx) = 0;
        let old = *avail_idx_ptr(v);
        *avail_ring_ptr(v, old as usize % QUEUE_LEN) = idx as u16;
        core::sync::atomic::compiler_fence(core::sync::atomic::Ordering::Release);
        *avail_idx_ptr(v) = old.wrapping_add(1);
        core::sync::atomic::compiler_fence(core::sync::atomic::Ordering::Release);
        io::outw(base + IO_QUEUE_NOTIFY, TX_QUEUE);
        NIC.tx_next = idx.wrapping_add(1);
        NIC.tx_inflight += 1;
        true
    }
}

pub fn recv_raw(buf: &mut [u8]) -> usize {
    unsafe {
        if !NIC.ready { return 0; }
        let v = &mut RX_VRING_PAGE.data as *mut u8;
        let used_idx = *used_idx_ptr(v);
        if used_idx == NIC.rx_used { return 0; }
        let slot = NIC.rx_used as usize % QUEUE_LEN;
        let elem = *used_elem_ptr(v, slot);
        let id = elem[0] as usize;
        // Bounds check: reject invalid descriptor IDs from device
        if id >= QUEUE_LEN { NIC.rx_used += 1; return 0; }
        let len = elem[1] as usize;
        let data_start = NIC.hdr_size;
        let data_len = if len > data_start { len - data_start } else { 0 };
        if data_len > 0 && data_len <= buf.len() {
            buf[..data_len].copy_from_slice(&RX_BUFS[id][data_start..data_start + data_len]);
        }
        // Replenish
        *desc_addr(v, id) = &raw mut RX_BUFS[id] as *mut u8 as u64;
        *desc_len(v, id) = BUF_SIZE as u32;
        *desc_flags(v, id) = VRING_DESC_F_WRITE;
        let old = *avail_idx_ptr(v);
        *avail_ring_ptr(v, old as usize % QUEUE_LEN) = id as u16;
        core::sync::atomic::compiler_fence(core::sync::atomic::Ordering::Release);
        *avail_idx_ptr(v) = old.wrapping_add(1);
        core::sync::atomic::compiler_fence(core::sync::atomic::Ordering::Release);
        io::outw(NIC.base + IO_QUEUE_NOTIFY, RX_QUEUE);
        process_tx_used();
        NIC.rx_used = NIC.rx_used.wrapping_add(1);
        len
    }
}
pub fn rx_debug() -> (u16, u16) {
    unsafe {
        let v = &RX_VRING_PAGE.data as *const u8;
        (*used_idx_ptr(v as *mut u8), NIC.rx_used)
    }
}

pub fn is_initialized() -> bool { unsafe { NIC.ready } }
pub fn get_mac() -> net::MacAddress { unsafe { NIC.mac } }

/// Process TX used ring to reclaim completed descriptors
fn process_tx_used() {
    unsafe {
        let tv = &TX_VRING_PAGE.data as *const u8;
        let tx_used = *used_idx_ptr(tv as *mut u8);
        let tx_head = NIC.tx_next.wrapping_sub(NIC.tx_inflight as usize) as u16;
        let tx_completed = tx_used.wrapping_sub(tx_head);
        if tx_completed > 0 {
            NIC.tx_inflight = NIC.tx_inflight.saturating_sub(tx_completed);
        }
    }
}
