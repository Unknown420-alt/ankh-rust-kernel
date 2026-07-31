use std::process::Command;
use std::env;

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=ankh.ld");
    println!("cargo:rerun-if-changed=boot32.S");
    println!("cargo:rerun-if-changed=entry64.S");
    println!("cargo:rerun-if-changed=src/arch/isr_stubs.S");
    println!("cargo:rerun-if-changed=src/arch/boot/user_shell.S");
    println!("cargo:rustc-link-arg=-Tankh.ld");

    let out_dir = env::var("OUT_DIR").unwrap();
    let manifest_dir = env::var("CARGO_MANIFEST_DIR").unwrap();

    let to_wsl = |p: &str| -> String {
        let w = p.replace("\\", "/");
        if w.len() >= 2 && w.as_bytes()[1] == b':' {
            let drive = (w.as_bytes()[0] as char).to_lowercase().next().unwrap();
            format!("/mnt/{}{}", drive, &w[2..])
        } else { w }
    };

    let out_dir_wsl = to_wsl(&out_dir);

    // Compile boot32.S
    let boot32_src = to_wsl(&format!("{manifest_dir}/boot32.S"));
    let boot32_o = format!("{out_dir_wsl}/boot32.o");
    let status = Command::new("wsl")
        .args(["--", "gcc", "-c", "-x", "assembler-with-cpp", "-o", &boot32_o, &boot32_src])
        .status().expect("WSL gcc failed");
    assert!(status.success(), "boot32.S compile failed");

    // Compile entry64.S
    let entry64_src = to_wsl(&format!("{manifest_dir}/entry64.S"));
    let entry64_o = format!("{out_dir_wsl}/entry64.o");
    let status = Command::new("wsl")
        .args(["--", "gcc", "-c", "-x", "assembler-with-cpp", "-o", &entry64_o, &entry64_src])
        .status().expect("WSL gcc failed");
    assert!(status.success(), "entry64.S compile failed");

    // Compile SMP trampoline
    let smp_src = to_wsl(&format!("{manifest_dir}/src/arch/boot/smp_entry.S"));
    let smp_o = format!("{out_dir_wsl}/smp_entry.o");
    let status = Command::new("wsl")
        .args(["--", "gcc", "-c", "-x", "assembler", "-o", &smp_o, &smp_src])
        .status().expect("WSL gcc failed");
    assert!(status.success(), "smp_entry.S compile failed");

    // Compile ISR stubs
    let isr_src = to_wsl(&format!("{manifest_dir}/src/arch/isr_stubs.S"));
    let isr_o = format!("{out_dir_wsl}/isr_stubs.o");
    let status = Command::new("wsl")
        .args(["--", "gcc", "-c", "-x", "assembler", "-o", &isr_o, &isr_src])
        .status().expect("WSL gcc failed");
    assert!(status.success(), "isr_stubs.S compile failed");

    // Compile user shell
    let ushell_src = to_wsl(&format!("{manifest_dir}/src/arch/boot/user_shell.S"));
    let ushell_o = format!("{out_dir_wsl}/user_shell.o");
    let ushell_bin = format!("{out_dir_wsl}/user_shell.bin");
    let status = Command::new("wsl")
        .args(["--", "gcc", "-c", "-x", "assembler", "-o", &ushell_o, &ushell_src])
        .status().expect("WSL gcc failed");
    assert!(status.success(), "user_shell.S compile failed");
    // Extract binary blob
    let status = Command::new("wsl")
        .args(["--", "objcopy", "-O", "binary", "-j", ".text", &ushell_o, &ushell_bin])
        .status().expect("WSL objcopy failed");
    assert!(status.success(), "user_shell objcopy failed");

    // Link all objects
    println!("cargo:rustc-link-arg={}", std::path::Path::new(&out_dir).join("boot32.o").to_str().unwrap());
    println!("cargo:rustc-link-arg={}", std::path::Path::new(&out_dir).join("entry64.o").to_str().unwrap());
    println!("cargo:rustc-link-arg={}", std::path::Path::new(&out_dir).join("isr_stubs.o").to_str().unwrap());
    println!("cargo:rustc-link-arg={}", std::path::Path::new(&out_dir).join("smp_entry.o").to_str().unwrap());
    // user_shell.o not needed — included via include_bytes! in ring3.rs
}
