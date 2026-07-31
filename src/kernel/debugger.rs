//! Minimal GDB remote serial protocol stub.

pub fn init() {
    crate::kernel::io::early_print("[DEBUG] Debugger stub initialized\n");
}

pub fn handle_gdb_command(cmd: &[u8]) -> [u8; 256] {
    let mut response = [0u8; 256];
    let mut pos = 0;

    match cmd {
        b"?" => {
            // Signal stop
            let resp = b"S05";
            response[..3].copy_from_slice(resp);
            pos = 3;
        }
        b"g" => {
            // Read general registers (stub)
            let resp = b"0000000000000000";
            response[..16].copy_from_slice(resp);
            pos = 16;
        }
        b"G" => {
            // Write general registers (stub)
            let resp = b"OK";
            response[..2].copy_from_slice(resp);
            pos = 2;
        }
        _ => {
            // Unknown command - return empty response
            pos = 0;
        }
    }
    response
}
