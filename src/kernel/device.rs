//! Device Server Framework - User-space device management for ANKH Kernel

use crate::kernel::capability::{CAP_EXEC, CAP_READ, CAP_WRITE};

pub const MAX_DEVICE_SERVERS: usize = 32;
pub const MAX_DEVICES_PER_SERVER: usize = 64;

#[derive(Debug, Clone, Copy)]
pub enum DeviceType {
    Block,
    Char,
    Network,
    Graphics,
    Input,
    Audio,
    Custom(u8),
}

pub const DEV_READ: u8 = CAP_READ;
pub const DEV_WRITE: u8 = CAP_WRITE;
pub const DEV_EXEC: u8 = CAP_EXEC;

#[derive(Debug, Clone, Copy)]
pub enum DeviceOperation {
    Read,
    Write,
    Ioctl(u32),
    Map,
    Unmap,
    Sync,
}

#[derive(Debug, Clone, Copy)]
pub struct DeviceRequest {
    pub device_id: u64,
    pub operation: DeviceOperation,
    pub buffer_addr: usize,
    pub buffer_size: usize,
    pub offset: u64,
    pub flags: u32,
}

#[derive(Debug, Clone, Copy)]
pub struct DeviceResponse {
    pub success: bool,
    pub bytes_transferred: usize,
    pub error_code: i32,
}

#[derive(Debug, Clone, Copy)]
pub struct Device {
    pub id: u64,
    pub device_type: DeviceType,
    pub name: [u8; 32],
    pub server_pid: u32,
    pub capabilities: u8,
}

impl Device {
    pub fn new(
        id: u64,
        device_type: DeviceType,
        name: &str,
        server_pid: u32,
        capabilities: u8,
    ) -> Self {
        let mut name_arr = [0u8; 32];
        let name_bytes = name.as_bytes();
        let len = name_bytes.len().min(31);
        name_arr[..len].copy_from_slice(&name_bytes[..len]);
        Device {
            id,
            device_type,
            name: name_arr,
            server_pid,
            capabilities,
        }
    }

    pub fn can_read(&self) -> bool {
        (self.capabilities & DEV_READ) != 0
    }
    pub fn can_write(&self) -> bool {
        (self.capabilities & DEV_WRITE) != 0
    }
    pub fn can_exec(&self) -> bool {
        (self.capabilities & DEV_EXEC) != 0
    }
}

#[derive(Debug, Clone, Copy)]
pub struct DeviceServer {
    pub pid: u32,
    pub name: [u8; 32],
    pub device_count: usize,
}

impl DeviceServer {
    pub fn new(pid: u32, name: &str) -> Self {
        let mut name_arr = [0u8; 32];
        let name_bytes = name.as_bytes();
        let len = name_bytes.len().min(31);
        name_arr[..len].copy_from_slice(&name_bytes[..len]);
        DeviceServer {
            pid,
            name: name_arr,
            device_count: 0,
        }
    }
}

use core::sync::atomic::{AtomicU64, AtomicUsize, Ordering};

pub struct DeviceManager {
    next_device_id: AtomicU64,
    servers: [Option<DeviceServer>; MAX_DEVICE_SERVERS],
    devices: [Option<Device>; MAX_DEVICES_PER_SERVER],
    server_count: AtomicUsize,
    device_count: AtomicUsize,
}

impl DeviceManager {
    pub const fn new() -> Self {
        DeviceManager {
            next_device_id: AtomicU64::new(1),
            servers: [None; MAX_DEVICE_SERVERS],
            devices: [None; MAX_DEVICES_PER_SERVER],
            server_count: AtomicUsize::new(0),
            device_count: AtomicUsize::new(0),
        }
    }

    pub fn register_server(&mut self, pid: u32, name: &str) -> Option<usize> {
        let count = self.server_count.load(Ordering::Relaxed);
        if count >= MAX_DEVICE_SERVERS {
            return None;
        }
        for i in 0..MAX_DEVICE_SERVERS {
            if self.servers[i].is_none() {
                self.servers[i] = Some(DeviceServer::new(pid, name));
                self.server_count.fetch_add(1, Ordering::Relaxed);
                return Some(i);
            }
        }
        None
    }

    pub fn unregister_server(&mut self, pid: u32) -> bool {
        for i in 0..MAX_DEVICE_SERVERS {
            if let Some(ref server) = self.servers[i] {
                if server.pid == pid {
                    self.servers[i] = None;
                    self.server_count.fetch_sub(1, Ordering::Relaxed);
                    self.unregister_devices_for_server(pid);
                    return true;
                }
            }
        }
        false
    }

    pub fn register_device(
        &mut self,
        server_pid: u32,
        device_type: DeviceType,
        name: &str,
        capabilities: u8,
    ) -> Option<u64> {
        let server_exists = self
            .servers
            .iter()
            .any(|s| s.map(|srv| srv.pid == server_pid).unwrap_or(false));
        if !server_exists {
            return None;
        }

        let count = self.device_count.load(Ordering::Relaxed);
        if count >= MAX_DEVICES_PER_SERVER {
            return None;
        }

        let device_id = self.next_device_id.fetch_add(1, Ordering::Relaxed);

        for i in 0..MAX_DEVICES_PER_SERVER {
            if self.devices[i].is_none() {
                self.devices[i] = Some(Device::new(
                    device_id,
                    device_type,
                    name,
                    server_pid,
                    capabilities,
                ));
                self.device_count.fetch_add(1, Ordering::Relaxed);

                for srv in &mut self.servers {
                    if let Some(ref mut server) = srv {
                        if server.pid == server_pid {
                            server.device_count += 1;
                        }
                    }
                }
                return Some(device_id);
            }
        }
        None
    }

    fn unregister_devices_for_server(&mut self, server_pid: u32) {
        for i in 0..MAX_DEVICES_PER_SERVER {
            if let Some(ref device) = self.devices[i] {
                if device.server_pid == server_pid {
                    self.devices[i] = None;
                    self.device_count.fetch_sub(1, Ordering::Relaxed);
                }
            }
        }
    }

    pub fn get_device(&self, device_id: u64) -> Option<&Device> {
        for i in 0..MAX_DEVICES_PER_SERVER {
            if let Some(ref device) = self.devices[i] {
                if device.id == device_id {
                    return Some(device);
                }
            }
        }
        None
    }

    pub fn get_device_mut(&mut self, device_id: u64) -> Option<&mut Device> {
        // First pass: find the index
        let mut found_index = None;
        let mut i = 0;
        while i < MAX_DEVICES_PER_SERVER {
            if let Some(ref device) = self.devices[i] {
                if device.id == device_id {
                    found_index = Some(i);
                    break;
                }
            }
            i += 1;
        }

        // Second pass: return the mutable reference
        if let Some(idx) = found_index {
            self.devices[idx].as_mut()
        } else {
            None
        }
    }

    pub fn handle_request(&mut self, request: &DeviceRequest) -> DeviceResponse {
        let device = match self.get_device(request.device_id) {
            Some(d) => d,
            None => {
                return DeviceResponse {
                    success: false,
                    bytes_transferred: 0,
                    error_code: -2,
                };
            }
        };

        match request.operation {
            DeviceOperation::Read => {
                if !device.can_read() {
                    return DeviceResponse {
                        success: false,
                        bytes_transferred: 0,
                        error_code: -1,
                    };
                }
            }
            DeviceOperation::Write => {
                if !device.can_write() {
                    return DeviceResponse {
                        success: false,
                        bytes_transferred: 0,
                        error_code: -1,
                    };
                }
            }
            DeviceOperation::Ioctl(_) | DeviceOperation::Map | DeviceOperation::Unmap => {
                if !device.can_exec() {
                    return DeviceResponse {
                        success: false,
                        bytes_transferred: 0,
                        error_code: -1,
                    };
                }
            }
            _ => {}
        }

        use crate::kernel::ipc::{send_notification, CapNotification, NotifyType};
        let notification = CapNotification::new(
            NotifyType::DataReady,
            0,
            0,
            request.device_id,
            request.buffer_addr,
        );

        if send_notification(device.server_pid, notification) {
            DeviceResponse {
                success: true,
                bytes_transferred: 0,
                error_code: 0,
            }
        } else {
            DeviceResponse {
                success: false,
                bytes_transferred: 0,
                error_code: -3,
            }
        }
    }
}

pub static mut DEVICE_MANAGER: DeviceManager = DeviceManager::new();

pub fn init() {
    use crate::kernel::io::early_print;
    early_print("[OK] Device server framework initialized\n");
}
