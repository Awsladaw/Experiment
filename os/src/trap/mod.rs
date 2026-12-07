mod context;

use core::arch::{asm, global_asm};

use crate::{loader, task};

pub use context::TrapContext;

global_asm!(include_str!("trap.S"));

unsafe extern "C" {
    fn __alltraps();
}

pub fn init() {
    let entry = __alltraps as *const () as usize;
    unsafe { asm!("csrw stvec, {}", in(reg) entry); }
    println!("[kernel] Trap entry set to {:#x}", entry);
}

fn syscall(id: usize, args: [usize; 3]) -> isize {
    match id {
        64 => {
            let [fd, addr, len] = args;
            if fd != 1 || !loader::user_buffer_valid(task::current_id(), addr, len) {
                return -1;
            }
            let bytes = unsafe { core::slice::from_raw_parts(addr as *const u8, len) };
            let Ok(text) = core::str::from_utf8(bytes) else {
                return -1;
            };
            print!("{}", text);
            len as isize
        }
        93 => {
            println!("[kernel] Application exited with code {}", args[0] as i32);
            task::exit_current();
        }
        124 => task::yield_current(),
        169 => crate::timer::get_time_ms() as isize,
        _ => -1,
    }
}

#[unsafe(no_mangle)]
extern "C" fn trap_handler(context: *mut TrapContext) {
    let cause: usize;
    let value: usize;
    unsafe {
        asm!("csrr {}, scause", out(reg) cause);
        asm!("csrr {}, stval", out(reg) value);
    }

    match cause {
        8 => {
            let cx = unsafe { &mut *context };
            cx.sepc += 4;
            cx.x[10] = syscall(cx.x[17], [cx.x[10], cx.x[11], cx.x[12]]) as usize;
        }
        2 | 7 | 15 => {
            println!("[kernel] Task fault: cause {:#x}, stval {:#x}", cause, value);
            task::exit_current();
        }
        _ => panic!("Unsupported trap {:#x}, stval = {:#x}", cause, value),
    }
}
