#![no_std]
#![no_main]

#[macro_use]
mod console;
mod lang_items;
mod sbi;

use core::arch::global_asm;

global_asm!(include_str!("entry.asm"));

fn clear_bss() {
    unsafe extern "C" {
        static mut sbss: u8;
        static mut ebss: u8;
    }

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
    println!("Hello, world!");
    panic!("Shutdown machine!");
}
