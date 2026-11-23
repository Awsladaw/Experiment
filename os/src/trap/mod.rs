mod context;

use core::arch::{asm, global_asm};

use crate::batch::{run_next_app, user_buffer_valid};

pub use context::TrapContext;

global_asm!(include_str!("trap.S"));

unsafe extern "C" {
    fn __alltraps();
}

pub fn init() {
    let entry = __alltraps as *const () as usize;
    unsafe {
        asm!("csrw stvec, {}", in(reg) entry);
    }
    println!("[kernel] Trap entry set to {:#x}", entry);
}

fn syscall(id: usize, args: [usize; 3]) -> isize {
    match id {
        64 => {
            let [fd, addr, len] = args;
            if fd != 1 || !user_buffer_valid(addr, len) {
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
            run_next_app();
        }
        _ => -1,
    }
}

#[unsafe(no_mangle)]
extern "C" fn trap_handler(context: *mut TrapContext) -> *mut TrapContext {
    let cause: usize;
    let fault_addr: usize;
    unsafe {
        asm!("csrr {}, scause", out(reg) cause);
        asm!("csrr {}, stval", out(reg) fault_addr);
    }

    match cause {
        8 => {
            let cx = unsafe { &mut *context };
            cx.sepc += 4;
            cx.x[10] = syscall(cx.x[17], [cx.x[10], cx.x[11], cx.x[12]]) as usize;
        }
        2 => {
            println!("[kernel] IllegalInstruction in application");
            run_next_app();
        }
        7 | 15 => {
            println!("[kernel] Store fault in application at {:#x}", fault_addr);
            run_next_app();
        }
        _ => panic!("Unsupported trap {:#x}, stval = {:#x}", cause, fault_addr),
    }

    context
}
