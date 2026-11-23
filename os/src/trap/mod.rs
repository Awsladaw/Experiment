mod context;

use core::arch::{asm, global_asm};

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

#[unsafe(no_mangle)]
extern "C" fn trap_handler(_cx: &mut TrapContext) -> &mut TrapContext {
    panic!("Trap dispatch is not implemented yet");
}
