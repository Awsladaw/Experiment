#![no_std]
#![no_main]
#![feature(alloc_error_handler)]

extern crate alloc;

#[macro_use]
mod console;
mod lang_items;
mod sbi;
mod loader;
mod task;
mod trap;
mod timer;
mod config;
mod mm;
mod sync;

use core::arch::global_asm;

global_asm!(include_str!("entry.asm"));

unsafe extern "C" {
    fn stext();
    fn etext();
    fn srodata();
    fn erodata();
    fn sdata();
    fn edata();
    fn boot_stack();
    fn boot_stack_top();

    static mut sbss: u8;
    static mut ebss: u8;
}

fn clear_bss() {
    let start = core::ptr::addr_of_mut!(sbss) as usize;
    let end = core::ptr::addr_of_mut!(ebss) as usize;

    for addr in start..end {
        unsafe {
            (addr as *mut u8).write_volatile(0);
        }
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn rust_main() -> ! {
    clear_bss();

    println!("[kernel] Hello, world!");

    mm::init();

    println!("[kernel] Memory initialization completed!");

    trap::run_trampoline_test();
}

global_asm!(include_str!(concat!(env!("OUT_DIR"), "/link_app.S")));
