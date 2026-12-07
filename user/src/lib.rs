#![no_std]
#![feature(linkage)]

#[macro_use]
pub mod console;
mod syscall;
mod lang_items;

pub fn write(fd: usize, buf: &[u8]) -> isize {
    syscall::sys_write(fd, buf)
}

pub fn exit(exit_code: i32) -> isize {
    syscall::sys_exit(exit_code)
}

fn clear_bss() {
    unsafe extern "C" {
        static mut start_bss: u8;
        static mut end_bss: u8;
    }

    let start = core::ptr::addr_of_mut!(start_bss) as usize;
    let end = core::ptr::addr_of_mut!(end_bss) as usize;

    for addr in start..end {
        unsafe {
            (addr as *mut u8).write_volatile(0);
        }
    }
}

#[unsafe(no_mangle)]
#[unsafe(link_section = ".text.entry")]
pub extern "C" fn _start() -> ! {
    clear_bss();
    exit(main());
    panic!("unreachable after sys_exit!");
}

#[linkage = "weak"]
#[unsafe(no_mangle)]
fn main() -> i32 {
    panic!("Cannot find main!");
}

pub fn yield_() -> isize {
    syscall::sys_yield()
}

pub fn get_time() -> isize {
    syscall::sys_get_time()
}
