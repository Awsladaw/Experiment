#![no_std]
#![no_main]

#[macro_use]
mod console;
mod lang_items;
mod sbi;
mod batch;
mod trap;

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
    trap::init();
    batch::init();

    println!("Hello, world!");
    println!(
        ".text [{:#x}, {:#x})",
        stext as *const () as usize,
        etext as *const () as usize
    );
    println!(
        ".rodata [{:#x}, {:#x})",
        srodata as *const () as usize,
        erodata as *const () as usize
    );
    println!(
        ".data [{:#x}, {:#x})",
        sdata as *const () as usize,
        edata as *const () as usize
    );
    println!(
        "boot_stack [{:#x}, {:#x})",
        boot_stack as *const () as usize,
        boot_stack_top as *const () as usize
    );
    println!(
        ".bss [{:#x}, {:#x})",
        core::ptr::addr_of_mut!(sbss) as usize,
        core::ptr::addr_of_mut!(ebss) as usize
    );
    println!("Hello, world!");
    panic!("Shutdown machine!");
}

global_asm!(include_str!(concat!(env!("OUT_DIR"), "/link_app.S")));
