#![no_std]
#![no_main]
#[macro_use]
mod console;
mod sbi;

use core::arch::global_asm;
use core::panic::PanicInfo;

global_asm!(include_str!("entry.asm"));

#[panic_handler]
fn panic(_info: &PanicInfo) -> ! {
    loop {}
}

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
    loop {}
}
