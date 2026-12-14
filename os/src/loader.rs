use core::{arch::asm, ptr};

const APP_BASE: usize = 0x80400000;
const APP_SLOT_SIZE: usize = 0x20000;
pub const MAX_APP_NUM: usize = 4;

unsafe extern "C" {
    static _num_app: usize;
}

pub fn app_base(id: usize) -> usize {
    APP_BASE + id * APP_SLOT_SIZE
}

pub fn load_apps() -> usize {
    let table = &raw const _num_app;
    let count = unsafe { table.read() };
    assert!((1..=MAX_APP_NUM).contains(&count), "Invalid app count");
    println!("[kernel] num_app = {}", count);

    for id in 0..count {
        let (start, end) = unsafe {
            (table.add(id + 1).read(), table.add(id + 2).read())
        };
        let size = end.checked_sub(start).expect("Invalid app range");
        assert!(size > 0 && size <= APP_SLOT_SIZE, "Invalid app size");

        let base = app_base(id);
        unsafe {
            ptr::write_bytes(base as *mut u8, 0, APP_SLOT_SIZE);
            ptr::copy_nonoverlapping(start as *const u8, base as *mut u8, size);
        }
        println!("[kernel] Loaded app_{} at {:#x}, {} bytes", id, base, size);
    }

    unsafe { asm!("fence.i"); }
    count
}

use crate::{task::TaskContext, trap::TrapContext};

const STACK_SIZE: usize = 4096 * 2;

#[repr(C, align(4096))]
#[derive(Clone, Copy)]
struct Stack([u8; STACK_SIZE]);

static mut KERNEL_STACKS: [Stack; MAX_APP_NUM] =
    [Stack([0; STACK_SIZE]); MAX_APP_NUM];
static mut USER_STACKS: [Stack; MAX_APP_NUM] =
    [Stack([0; STACK_SIZE]); MAX_APP_NUM];

pub fn init_app_context(id: usize) -> usize {
    assert!(id < MAX_APP_NUM);

    let user_top = (&raw mut USER_STACKS as usize) + (id + 1) * STACK_SIZE;
    let kernel_top = (&raw mut KERNEL_STACKS as usize) + (id + 1) * STACK_SIZE;
    let trap_addr = kernel_top - core::mem::size_of::<TrapContext>();
    let task_addr = trap_addr - core::mem::size_of::<TaskContext>();

    unsafe {
        (trap_addr as *mut TrapContext)
            .write(TrapContext::app_init_context(app_base(id), user_top));
        (task_addr as *mut TaskContext).write(TaskContext::first_run());
    }

    println!(
        "[kernel] app_{} user stack top = {:#x}, task context = {:#x}",
        id, user_top, task_addr
    );
    task_addr
}

pub fn user_buffer_valid(id: usize, addr: usize, len: usize) -> bool {
    let Some(end) = addr.checked_add(len) else {
        return false;
    };
    let base = app_base(id);
    let stack_base = (&raw const USER_STACKS as usize) + id * STACK_SIZE;

    (addr >= base && end <= base + APP_SLOT_SIZE)
        || (addr >= stack_base && end <= stack_base + STACK_SIZE)
}

pub fn get_num_app() -> usize {
    unsafe { (&raw const _num_app).read() }
}

pub fn get_app_data(id: usize) -> &'static [u8] {
    let count = get_num_app();
    assert!(id < count);

    let table = &raw const _num_app;
    unsafe {
        let start = table.add(id + 1).read();
        let end = table.add(id + 2).read();
        let len = end.checked_sub(start).expect("Invalid ELF image range");
        core::slice::from_raw_parts(start as *const u8, len)
    }
}
