//! Minimal build system stub.

pub fn init() {
    crate::kernel::io::early_print("[BUILD] Build system stub initialized\n");
}

pub fn compile_file(filename: &str) -> bool {
    crate::kernel::io::early_print("[BUILD] Compile: ");
    crate::kernel::io::early_print(filename);
    crate::kernel::io::early_print("\n");
    crate::kernel::io::early_print("[BUILD] Compiler not available\n");
    false
}
