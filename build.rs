fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=linker.ld");
    println!("cargo:rustc-link-arg=-Tlinker.ld");

    // Patch the PVH note entry in the built kernel ELF
    fix_pvh_boot();
}

fn fix_pvh_boot() {
    use std::fs::{File, OpenOptions};
    use std::io::{Read, Seek, SeekFrom, Write};
    use std::process::Command;

    // Get the output binary path
    let out_dir = std::env::var("CARGO_TARGET_DIR").unwrap_or_else(|_| "target".to_string());
    let kernel_path = format!("{}/x86_64-unknown-none/release/ankh", out_dir);

    // Check if kernel exists
    if !std::path::Path::new(&kernel_path).exists() {
        return;
    }

    // Read the kernel ELF
    let mut file = match File::open(&kernel_path) {
        Ok(f) => f,
        Err(e) => {
            println!("cargo:warning=Could not open kernel: {}", e);
            return;
        }
    };

    // Read ELF header to get entry point
    let mut header = [0u8; 64];
    if file.read(&mut header).is_err() {
        return;
    }

    // Entry point is at offset 0x18 (8 bytes)
    let entry = u64::from_le_bytes([
        header[0x18],
        header[0x19],
        header[0x1a],
        header[0x1b],
        header[0x1c],
        header[0x1d],
        header[0x1e],
        header[0x1f],
    ]);

    println!("cargo:warning=Kernel entry point: {:#x}", entry);

    // Read the full file
    let mut kernel = Vec::new();
    if file.seek(SeekFrom::Start(0)).is_err() {
        return;
    }
    if file.read_to_end(&mut kernel).is_err() {
        return;
    }

    // Find the PVH note and extract the kernel code
    // Format: namesz(4) + descsz(4) + type(4) + name + desc
    // PVH: namesz=5, descsz=16, type=2 (0x20000), name="Linux\x00\x00"

    let mut pvh_note_offset = 0;
    for i in 0..kernel.len() - 32 {
        if kernel[i] == 5 && kernel[i + 4] == 16 && kernel[i + 8] == 0 && kernel[i + 9] == 2 {
            // Found PVH note - check for "Linux" at i + 12
            if i + 20 < kernel.len() {
                let name_ptr = i + 12;
                if name_ptr + 8 <= kernel.len() {
                    let name = String::from_utf8_lossy(&kernel[name_ptr..name_ptr + 8]);
                    if name.starts_with("Linux") {
                        pvh_note_offset = i;
                        println!("cargo:warning=Found PVH note at offset {:#x}", i);
                        break;
                    }
                }
            }
        }
    }

    if pvh_note_offset == 0 {
        println!("cargo:warning=Could not find PVH note");
        return;
    }

    // Fix the entry in the PVH note (at offset + 20)
    let note_entry_offset = pvh_note_offset + 20;
    if note_entry_offset + 8 <= kernel.len() {
        kernel[note_entry_offset] = (entry & 0xff) as u8;
        kernel[note_entry_offset + 1] = ((entry >> 8) & 0xff) as u8;
        kernel[note_entry_offset + 2] = ((entry >> 16) & 0xff) as u8;
        kernel[note_entry_offset + 3] = ((entry >> 24) & 0xff) as u8;
        kernel[note_entry_offset + 4] = ((entry >> 32) & 0xff) as u8;
        kernel[note_entry_offset + 5] = ((entry >> 40) & 0xff) as u8;
        kernel[note_entry_offset + 6] = ((entry >> 48) & 0xff) as u8;
        kernel[note_entry_offset + 7] = ((entry >> 56) & 0xff) as u8;
        println!("cargo:warning=Fixed PVH note entry to {:#x}", entry);
    }

    // Now fix the PT_NOTE program header to point to offset 0x80
    // Program headers start at offset e_phoff (0x40 typically)
    let phoff = u64::from_le_bytes([
        header[0x20],
        header[0x21],
        header[0x22],
        header[0x23],
        0,
        0,
        0,
        0,
    ]) as usize;
    let phentsize = u16::from_le_bytes([header[0x36], header[0x37]]) as usize;
    let phnum = u16::from_le_bytes([header[0x38], header[0x39]]) as usize;

    println!(
        "cargo:warning=Program headers at {:#x}, {} entries",
        phoff, phnum
    );

    // Find PT_NOTE (type 4) and fix its offset to 0x80
    for i in 0..phnum {
        let ph_start = phoff + (i * phentsize);
        if ph_start + phentsize > kernel.len() {
            continue;
        }

        let ph_type = u32::from_le_bytes([
            kernel[ph_start],
            kernel[ph_start + 1],
            kernel[ph_start + 2],
            kernel[ph_start + 3],
        ]);

        if ph_type == 4 {
            // PT_NOTE - fix p_offset to 0x80
            println!(
                "cargo:warning=Fixing PT_NOTE p_offset from {:#x} to 0x80",
                u64::from_le_bytes([
                    kernel[ph_start + 8],
                    kernel[ph_start + 9],
                    kernel[ph_start + 10],
                    kernel[ph_start + 11],
                    0,
                    0,
                    0,
                    0
                ])
            );

            kernel[ph_start + 8] = 0x80;
            kernel[ph_start + 9] = 0;
            kernel[ph_start + 10] = 0;
            kernel[ph_start + 11] = 0;
            // p_filesz and p_memsz should remain the same (at offsets + 0x20 and + 0x28)
            println!("cargo:warning=PT_NOTE fixed successfully");
        }
    }

    // Write back the fixed kernel
    let mut out_file = match OpenOptions::new().write(true).open(&kernel_path) {
        Ok(f) => f,
        Err(e) => {
            println!("cargo:warning=Could not write kernel: {}", e);
            return;
        }
    };

    if out_file.write_all(&kernel).is_ok() {
        println!("cargo:warning=PVH boot fix complete");
    }
}
