use core::{arch::asm, ptr};

const APP_BASE: usize = 0x80400000;
const APP_SIZE_LIMIT: usize = 0x20000;

unsafe extern "C" {
    static _num_app: usize;
}

pub fn init() {
    let table = &raw const _num_app;
    let count = unsafe { table.read() };
    assert!(count > 0 && count <= 16, "Invalid app count");
    println!("[kernel] num_app = {}", count);

    for id in 0..count {
        let (start, end) = unsafe { (table.add(id + 1).read(), table.add(id + 2).read()) };
        println!("[kernel] app_{} [{:#x}, {:#x})", id, start, end);
    }

    let (start, end) = unsafe { (table.add(1).read(), table.add(2).read()) };
    let size = end.checked_sub(start).expect("Invalid app range");
    assert!(size > 0 && size <= APP_SIZE_LIMIT, "Invalid app size");

    unsafe {
        ptr::write_bytes(APP_BASE as *mut u8, 0, APP_SIZE_LIMIT);
        ptr::copy_nonoverlapping(start as *const u8, APP_BASE as *mut u8, size);
        asm!("fence.i");
    }
    println!("[kernel] Loaded app_0 at {:#x}, {} bytes", APP_BASE, size);
    let context = prepare_context(APP_BASE);
    println!("[kernel] Initial trap context at {:#x}", context as usize);
}

use crate::trap::TrapContext;

const STACK_SIZE: usize = 4096 * 2;

#[repr(C, align(4096))]
struct Stack([u8; STACK_SIZE]);

static mut KERNEL_STACK: Stack = Stack([0; STACK_SIZE]);
static mut USER_STACK: Stack = Stack([0; STACK_SIZE]);

fn prepare_context(entry: usize) -> *mut TrapContext {
    let user_top = (&raw mut USER_STACK as usize) + STACK_SIZE;
    let kernel_top = (&raw mut KERNEL_STACK as usize) + STACK_SIZE;
    let context = (kernel_top - core::mem::size_of::<TrapContext>()) as *mut TrapContext;

    unsafe {
        context.write(TrapContext::app_init_context(entry, user_top));
    }
    context
}
