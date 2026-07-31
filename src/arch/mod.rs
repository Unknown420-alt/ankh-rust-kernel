//! Architecture module - x86_64

#![allow(ambiguous_glob_reexports)]

pub mod apic;
pub mod boot;
pub mod context;
pub mod cpu;
pub mod gdt;
pub mod idt;
pub mod keyboard;
pub mod mouse;
pub mod paging;
pub mod tss;
pub mod vga;

#[allow(ambiguous_glob_reexports)] pub use apic::*;
#[allow(ambiguous_glob_reexports)] pub use context::*;
#[allow(ambiguous_glob_reexports)] pub use cpu::*;
#[allow(ambiguous_glob_reexports)] pub use gdt::*;
#[allow(ambiguous_glob_reexports)] pub use idt::*;
#[allow(ambiguous_glob_reexports)] pub use paging::*;
#[allow(ambiguous_glob_reexports)] pub use tss::*;
