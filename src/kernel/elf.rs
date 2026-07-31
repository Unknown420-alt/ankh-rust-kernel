//! ELF Loader for ANKH Kernel

use core::mem::size_of;

pub const ELF_MAGIC: [u8; 4] = [0x7F, b'E', b'L', b'F'];

#[derive(Debug, Clone, Copy)]
pub enum ElfClass {
    ELFCLASS32 = 1,
    ELFCLASS64 = 2,
}

#[derive(Debug, Clone, Copy)]
pub enum ElfData {
    ELFDATA2LSB = 1,
    ELFDATA2MSB = 2,
}

#[derive(Debug, Clone, Copy)]
pub enum ElfType {
    ET_NONE = 0,
    ET_REL = 1,
    ET_EXEC = 2,
    ET_DYN = 3,
    ET_CORE = 4,
}

#[derive(Debug, Clone, Copy)]
#[repr(C, packed)]
pub struct ElfHeader {
    pub magic: [u8; 4],
    pub class: u8,
    pub endian: u8,
    pub version: u8,
    pub os_abi: u8,
    pub abi_version: u8,
    pub padding: [u8; 7],
    pub e_type: u16,
    pub e_machine: u16,
    pub e_version: u32,
    pub e_entry: u64,
    pub e_phoff: u64,
    pub e_shoff: u64,
    pub e_flags: u32,
    pub e_ehsize: u16,
    pub e_phentsize: u16,
    pub e_phnum: u16,
    pub e_shentsize: u16,
    pub e_shnum: u16,
    pub e_shstrndx: u16,
}

#[derive(Debug, Clone, Copy)]
#[repr(C, packed)]
pub struct ProgramHeader {
    pub p_type: u32,
    pub p_flags: u32,
    pub p_offset: u64,
    pub p_vaddr: u64,
    pub p_paddr: u64,
    pub p_filesz: u64,
    pub p_memsz: u64,
    pub p_align: u64,
}

pub const PT_LOAD: u32 = 1;
pub const PT_DYNAMIC: u32 = 2;
pub const PT_INTERP: u32 = 3;
pub const PT_NOTE: u32 = 4;

pub const PF_X: u32 = 1;
pub const PF_W: u32 = 2;
pub const PF_R: u32 = 4;

impl ElfHeader {
    pub fn is_valid(&self) -> bool {
        self.magic == ELF_MAGIC
            && self.class == ElfClass::ELFCLASS64 as u8
            && self.endian == ElfData::ELFDATA2LSB as u8
    }

    pub fn get_program_headers(&self, data: &[u8]) -> &[ProgramHeader] {
        let phoff = self.e_phoff as usize;
        let phentsize = self.e_phentsize as usize;
        let phnum = self.e_phnum as usize;

        if phoff + phentsize * phnum > data.len() {
            return &[];
        }

        unsafe {
            core::slice::from_raw_parts(data.as_ptr().add(phoff) as *const ProgramHeader, phnum)
        }
    }
}

pub struct ElfLoader {
    pub entry: u64,
    pub load_addr: u64,
    pub load_size: usize,
}

impl ElfLoader {
    pub const fn new() -> Self {
        ElfLoader {
            entry: 0,
            load_addr: 0,
            load_size: 0,
        }
    }

    pub fn load(&mut self, data: &[u8]) -> Option<u64> {
        if data.len() < size_of::<ElfHeader>() {
            return None;
        }

        let header = unsafe { &*(data.as_ptr() as *const ElfHeader) };

        if !header.is_valid() {
            return None;
        }

        self.entry = header.e_entry;

        let program_headers = header.get_program_headers(data);

        let mut total_size = 0usize;
        let mut min_vaddr = u64::MAX;
        let mut max_vaddr = 0u64;

        for ph in program_headers {
            if ph.p_type == PT_LOAD {
                // D1: Check for overflow - vaddr + memsz must not wrap
                if ph.p_memsz > 0 && ph.p_vaddr.checked_add(ph.p_memsz).is_none() {
                    return None;
                }
                // E14: Reject W+X segments (both writable and executable)
                if ph.p_flags & PF_W != 0 && ph.p_flags & PF_X != 0 {
                    return None;
                }
                if ph.p_vaddr < min_vaddr {
                    min_vaddr = ph.p_vaddr;
                }
                let end = ph.p_vaddr + ph.p_memsz;
                if end > max_vaddr {
                    max_vaddr = end;
                }
            }
        }

        if min_vaddr == u64::MAX {
            return None;
        }

        // D2: Validate total range doesn't overflow and fits within user address space
        if max_vaddr <= min_vaddr {
            return None;
        }
        if max_vaddr - min_vaddr > 0x80000000 {
            return None;
        }

        total_size = (max_vaddr - min_vaddr) as usize;
        self.load_addr = min_vaddr;
        self.load_size = total_size;

        Some(header.e_entry)
    }

    pub fn get_load_info(&self) -> (u64, usize) {
        (self.load_addr, self.load_size)
    }
}

pub fn init() {
    use crate::kernel::io::early_print;
    early_print("[OK] ELF loader initialized\n");
}
