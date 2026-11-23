use core::{arch::asm, ptr, sync::atomic::{AtomicUsize, Ordering}};

use crate::{sbi::shutdown, trap::TrapContext};

const APP_BASE: usize = 0x80400000;
const APP_SIZE_LIMIT: usize = 0x20000;
const STACK_SIZE: usize = 4096 * 2;

#[repr(C, align(4096))]
struct Stack([u8; STACK_SIZE]);

static mut KERNEL_STACK: Stack = Stack([0; STACK_SIZE]);
static mut USER_STACK: Stack = Stack([0; STACK_SIZE]);
static NEXT_APP: AtomicUsize = AtomicUsize::new(0);

unsafe extern "C" {
    static _num_app: usize;
    fn __restore(context: *mut TrapContext) -> !;
}

fn app_table() -> &'static [usize] {
    let table = &raw const _num_app;
    let count = unsafe { table.read() };
    assert!(count > 0 && count <= 16, "Invalid app count");
    unsafe { core::slice::from_raw_parts(table.add(1), count + 1) }
}

pub fn init() {
    let table = app_table();
    println!("[kernel] num_app = {}", table.len() - 1);
    for (id, range) in table.windows(2).enumerate() {
        println!("[kernel] app_{} [{:#x}, {:#x})", id, range[0], range[1]);
    }
}

pub fn user_buffer_valid(addr: usize, len: usize) -> bool {
    let Some(end) = addr.checked_add(len) else {
        return false;
    };
    let stack_base = &raw const USER_STACK as usize;
    (addr >= APP_BASE && end <= APP_BASE + APP_SIZE_LIMIT)
        || (addr >= stack_base && end <= stack_base + STACK_SIZE)
}

pub fn run_next_app() -> ! {
    let table = app_table();
    let id = NEXT_APP.fetch_add(1, Ordering::Relaxed);

    if id >= table.len() - 1 {
        println!("[kernel] All applications completed!");
        shutdown();
    }

    let start = table[id];
    let size = table[id + 1].checked_sub(start).expect("Invalid app range");
    assert!(size > 0 && size <= APP_SIZE_LIMIT, "Invalid app size");
    println!("[kernel] Loading app_{}", id);

    let user_base = &raw mut USER_STACK as usize;
    let user_top = user_base + STACK_SIZE;
    let kernel_top = (&raw mut KERNEL_STACK as usize) + STACK_SIZE;
    let context = (kernel_top - core::mem::size_of::<TrapContext>()) as *mut TrapContext;

    unsafe {
        ptr::write_bytes(APP_BASE as *mut u8, 0, APP_SIZE_LIMIT);
        ptr::copy_nonoverlapping(start as *const u8, APP_BASE as *mut u8, size);
        ptr::write_bytes(user_base as *mut u8, 0, STACK_SIZE);
        asm!("fence.i");
        context.write(TrapContext::app_init_context(APP_BASE, user_top));
        __restore(context);
    }
}
